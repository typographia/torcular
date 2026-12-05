#!/usr/bin/env bash
# Torcular performance lint gate (coreseekdev/rust-perf-lint).
#
# The submodule carries the tool; perf-lint.toml classifies every workspace
# member (strict = parse/interpret/layout/render hot path) and
# perf-lint-baseline.json freezes today's debt so only regressions fail.
#
#   tools/perf-lint.sh                     # enforce against the baseline
#   tools/perf-lint.sh --mode report --tier all
#   tools/perf-lint.sh --tier relaxed
#
# L1 (strict clippy.toml) is not wired yet, so clippy is skipped by default;
# pass --no-skip-clippy and a CLIPPY_CONF_DIR to opt in.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SUB="$ROOT/tools/rust-perf-lint"

if [[ ! -x "$SUB/scripts/perf-lint.sh" ]]; then
    echo "error: submodule tools/rust-perf-lint is not initialized." >&2
    echo "run: git submodule update --init --recursive tools/rust-perf-lint" >&2
    exit 2
fi

exec bash "$SUB/scripts/perf-lint.sh" \
    --workspace "$ROOT" \
    --config "$ROOT/perf-lint.toml" \
    --baseline "$ROOT/perf-lint-baseline.json" \
    --mode enforce \
    --tier strict \
    --skip-clippy \
    "$@"
