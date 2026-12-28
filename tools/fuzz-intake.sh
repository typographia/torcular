#!/usr/bin/env bash
# Sanitize a libFuzzer artifact and add it to the regression corpus.
#
#   tools/fuzz-intake.sh load fuzz/artifacts/load/crash-<hash>
#
# The artifact must replay cleanly (one run, no crash); a still-crashing
# input is a release blocker, not corpus material.  Accepted inputs are
# stored under fuzz/corpus/<target>/ by content hash and copied to
# fuzz/regressions/<target>/ for the checked-in regression set.
set -euo pipefail
cd "$(dirname "$0")/.."
target="${1:?usage: tools/fuzz-intake.sh <load|render> <artifact>}"
artifact="${2:?usage: tools/fuzz-intake.sh <load|render> <artifact>}"
[ -f "$artifact" ] || { echo "no such artifact: $artifact" >&2; exit 2; }
case "$target" in load|render) ;; *) echo "unknown target: $target" >&2; exit 2;; esac

echo "replaying $artifact against $target"
if ! cargo +nightly fuzz run "$target" "$artifact" -- -runs=1 >/tmp/fuzz-intake.log 2>&1; then
  echo "artifact still crashes; reduce it with: cargo +nightly fuzz tmin $target $artifact" >&2
  tail -20 /tmp/fuzz-intake.log >&2
  exit 1
fi

scrubbed="$(mktemp)"
trap 'rm -f "$scrubbed"' EXIT
python3 tools/fuzz-scrub.py "$artifact" "$scrubbed"
echo "replaying scrubbed artifact against $target"
if ! cargo +nightly fuzz run "$target" "$scrubbed" -- -runs=1 >/tmp/fuzz-intake.log 2>&1; then
  echo "scrubbed artifact no longer replays cleanly; inspect metadata scrub" >&2
  tail -20 /tmp/fuzz-intake.log >&2
  exit 1
fi

hash="$(sha256sum "$scrubbed" | cut -d" " -f1)"
mkdir -p "fuzz/corpus/$target" "fuzz/regressions/$target"
dest="fuzz/corpus/$target/$hash"
cp "$scrubbed" "$dest"
cp "$scrubbed" "fuzz/regressions/$target/$hash"
echo "added $dest"
echo "run the regression suite with: cargo test -p torcular-syntax -p torcular-content"
