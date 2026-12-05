#!/bin/sh
# Staged translation chain: open pages -> import pairs -> inspect -> write.
#
# Each stage is a separate torcular invocation with a JSON artifact, so the
# unit inventory, the imported targets, and the typeset verdicts can be
# checked before the next step runs.  The translator step is a placeholder
# ("中文译文 <id>"); set TRANSLATE_CMD to a command that reads the units JSON
# and writes the pairs JSON to translate for real.
#
# usage: tools/translate-chain.sh <in.pdf> <out-dir> <font.ttf> [page-export]
#   TRANSLATE_CMD='my-translator units.json pairs.json' overrides stage 2.
set -e
IN="$1"
DIR="$2"
FONT="$3"
PAGES="${4:-1}"
TORCULAR="${TORCULAR:-torcular}"
mkdir -p "$DIR"
if [ -z "$FONT" ]; then
  echo "usage: tools/translate-chain.sh <in.pdf> <out-dir> <font.ttf> [page]" >&2
  exit 2
fi

echo "[1/5] open pages -> $DIR/01-units.json, $DIR/01-pages.pdf"
"$TORCULAR" translate-dual "$IN" "$DIR/01-pages.pdf" \
  --stage pages --report "$DIR/01-units.json"

echo "[2/5] translate units -> $DIR/02-pairs.json"
if [ -n "${TRANSLATE_CMD:-}" ]; then
  sh -c "$TRANSLATE_CMD \"$DIR/01-units.json\" \"$DIR/02-pairs.json\""
else
  python3 - "$DIR/01-units.json" "$DIR/02-pairs.json" <<'PY'
import json, sys
units = json.load(open(sys.argv[1]))
pairs = []
for page in units.get("units", []):
    for unit in page["units"]:
        if unit["status"] == "untranslated":
            continue
        pairs.append({
            "id": unit["id"],
            "source": unit["source"],
            "target": "中文译文 %d" % unit["id"],
        })
json.dump({"schema": "torcular.translate.pairs.v1", "pairs": pairs},
          open(sys.argv[2], "w"), ensure_ascii=False, indent=1)
print("  %d pairs" % len(pairs))
PY
fi

echo "[3/5] import pairs -> $DIR/03-pairs-report.json"
"$TORCULAR" translate-dual "$IN" "$DIR/03-pairs.pdf" \
  --stage pairs --pairs "$DIR/02-pairs.json" --report "$DIR/03-pairs-report.json"

echo "[4/5] inspect targets -> $DIR/04-fit.json"
"$TORCULAR" translate-dual "$IN" "$DIR/04-inspect.pdf" \
  --stage inspect --pairs "$DIR/02-pairs.json" --font "$FONT" \
  --report "$DIR/04-fit.json"

echo "[5/5] write -> $DIR/05-out.pdf"
"$TORCULAR" translate-dual "$IN" "$DIR/05-out.pdf" \
  --pairs "$DIR/02-pairs.json" --font "$FONT" --report "$DIR/05-report.json"
"$TORCULAR" export "$DIR/05-out.pdf" --out "$DIR/06-png" --pages "$PAGES" --dpi 110
"$TORCULAR" export "$DIR/05-out.pdf" --out "$DIR/06-svg" --pages "$PAGES" --svg
echo "wrote $DIR/05-out.pdf, $DIR/06-png, $DIR/06-svg"
