#!/usr/bin/env bash
# Headless smoke for the reader: start its dev server, drive Chrome over CDP
# and exit with the smoke script's status.
#
#   tools/reader-smoke.sh [smoke args...]
#
# The reader checkout is expected next to this repository (`../torcular-reader`);
# override with TORCULAR_READER.  READER_PORT picks the dev server port
# (default 8080).  Extra arguments are passed to scripts/smoke.mjs, e.g.
# `--url 'http://localhost:8080/?file=samples/a11y.pdf' --wait 12000`.
set -euo pipefail

here=$(cd "$(dirname "$0")/.." && pwd)
reader=${TORCULAR_READER:-"$here/../torcular-reader"}
port=${READER_PORT:-8080}

if [ ! -d "$reader/scripts" ]; then
  echo "reader checkout not found at $reader (set TORCULAR_READER)" >&2
  exit 2
fi

cd "$reader"
PORT="$port" node scripts/dev.mjs >/dev/null 2>&1 &
server=$!
trap 'kill "$server" 2>/dev/null || true' EXIT

# Wait for the static server to answer before launching Chrome.
node - "$port" <<'EOF'
const port = process.argv[2];
const url = `http://127.0.0.1:${port}/index.html`;
const deadline = Date.now() + 15000;
(async () => {
  while (Date.now() < deadline) {
    try {
      const response = await fetch(url);
      if (response.ok) {
        process.exit(0);
      }
    } catch {
      // not up yet
    }
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
  console.error(`reader dev server did not answer on ${url}`);
  process.exit(1);
})();
EOF

status=0
node scripts/smoke.mjs "$@" || status=$?
exit "$status"
