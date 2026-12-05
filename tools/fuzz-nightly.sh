#!/usr/bin/env bash
# Daily parser/interpreter/raster fuzz window.
#
# Install the timer from tools/systemd (see fuzz/README.md) or run this by
# hand.  The defaults are deliberately short so the timer stays out of the
# way; override the rounds with ROUNDS / SECONDS_PER_ROUND.
set -euo pipefail
cd "$(dirname "$0")/.."
export ROUNDS="${ROUNDS:-2}"
export SECONDS_PER_ROUND="${SECONDS_PER_ROUND:-600}"
echo "torcular fuzz: $ROUNDS rounds x ${SECONDS_PER_ROUND}s"
exec fuzz/campaign.sh
