#!/usr/bin/env bash
# Verify the trees on disk against refs.lock.  Read-only; exits non-zero on
# drift so it can run in CI.
#
#   tools/check-refs.sh           verify commits, work-tree cleanliness, licences
#   tools/check-refs.sh --write   (re)generate refs.lock from the trees on disk
#
# Checks per entry:
#   present   refs/<path>/.git exists
#   commit    HEAD == pinned commit
#   dirty     no tracked modification (refs/ is read-only by policy;
#             two pre-existing local patches are exempt, see refs-lib.sh)
#   licence   sha256 of the recorded licence file matches
set -euo pipefail
. "$(dirname "$0")/refs-lib.sh"

write=0
[ "${1:-}" = "--write" ] && write=1

bad=0
report() { printf '%-8s %-40s %s\n' "$1" "$2" "$3"; [ "$1" = FAIL ] && bad=1; return 0; }

if [ "$write" = 1 ]; then
    out=$(mktemp); trap 'rm -f "$out"' EXIT
    printf '# refs.lock -- pinned reference trees for Torcular.\n' >"$out"
    printf '# path\turl\tcommit\tlicence-file\tsha256\n' >>"$out"
    while IFS=$'\t' read -r path lic; do
        d=$REFS/$path
        if [ ! -d "$d/.git" ]; then
            report FAIL "$path" "missing (run tools/refresh-refs.sh)"
            continue
        fi
        url=$(normalize_url "$(git -C "$d" remote get-url origin 2>/dev/null || echo '-')")
        commit=$(git -C "$d" rev-parse HEAD)
        [ "$lic" = "-" ] && lic=$(licence_of "$path")
        lsha=-
        [ "$lic" != - ] && lsha=$(sha256_of "$d/$lic")
        printf '%s\t%s\t%s\t%s\t%s\n' "$path" "$url" "$commit" "$lic" "$lsha" >>"$out"
        report PIN "$path" "${commit:0:12} $lic"
    done < <(manifest_entries)
    mv "$out" "$LOCK"
    echo "wrote $LOCK"
    exit $bad
fi

while IFS=$'\t' read -r path url commit lic lsha; do
    d=$REFS/$path
    if [ ! -d "$d/.git" ]; then report FAIL "$path" "missing (run tools/refresh-refs.sh)"; continue; fi
    h=$(head_of "$path")
    if [ "$h" != "$commit" ]; then report FAIL "$path" "HEAD ${h:0:12} != pinned ${commit:0:12}"; continue; fi
    if ! dirty_exempt "$path" && ! git -C "$d" diff --ignore-cr-at-eol --quiet -- 2>/dev/null; then
        report FAIL "$path" "tracked files modified (refs/ is read-only)"
        continue
    fi
    if [ "$lic" != - ]; then
        if [ ! -f "$d/$lic" ]; then report FAIL "$path" "licence file $lic vanished"; continue; fi
        now=$(sha256_of "$d/$lic")
        [ "$now" != "$lsha" ] && { report FAIL "$path" "licence $lic hash drifted"; continue; }
    fi
    report OK "$path" "${commit:0:12} $lic"
done < <(lock_entries)

exit $bad
