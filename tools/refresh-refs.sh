#!/usr/bin/env bash
# Re-clone or move every reference in refs.lock to its pinned commit.
#
#   tools/refresh-refs.sh            restore every tree at its pinned commit
#   tools/refresh-refs.sh --update   move every pin to upstream HEAD, then
#                                    rewrite refs.lock (licence hashes included)
#   tools/refresh-refs.sh <path>...  only the named entries (e.g. engines/pdf.js)
#
# Trees are shallow (--depth 1 --single-branch).  A pinned commit that is not
# on the current branch head is fetched by SHA; if the server refuses that
# (allowReachableSHA1InWant off), the tree is re-cloned in full for the one
# checkout and left detached.  refs/ is read-only by policy: nothing here
# writes into a reference tree except git's own checkout.
set -euo pipefail
. "$(dirname "$0")/refs-lib.sh"

update=0
want=()
for a in "$@"; do
    case $a in
        --update) update=1 ;;
        -h|--help) sed -n '2,13p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        -*) echo "unknown option: $a" >&2; exit 2 ;;
        *) want+=("$a") ;;
    esac
done

selected() {
    [ ${#want[@]} -eq 0 ] && return 0
    local w
    for w in "${want[@]}"; do [ "$w" = "$1" ] && return 0; done
    return 1
}

clone() { # path url
    mkdir -p "$(dirname "$REFS/$1")"
    echo "clone   $1"
    git clone --depth 1 --single-branch -q "$2" "$REFS/$1"
}

checkout() { # path commit
    git -C "$REFS/$1" checkout -q --detach "$2" 2>/dev/null && return 0
    echo "        $2 not on the shallow branch; fetching by sha"
    git -C "$REFS/$1" fetch -q --depth 1 origin "$2" 2>/dev/null &&
        git -C "$REFS/$1" checkout -q --detach "$2" 2>/dev/null && return 0
    return 1
}

newlock=$(mktemp)
trap 'rm -f "$newlock"' EXIT
printf '# refs.lock -- pinned reference trees for Torcular.\n' >"$newlock"
printf '# path\turl\tcommit\tlicence-file\tsha256\n' >>"$newlock"

fail=0
while IFS=$'\t' read -r path url commit lic lsha; do
    selected "$path" || { printf '%s\t%s\t%s\t%s\t%s\n' "$path" "$url" "$commit" "$lic" "$lsha" >>"$newlock"; continue; }

    if [ ! -d "$REFS/$path/.git" ]; then
        clone "$path" "$url"
    fi

    if [ "$update" = 1 ]; then
        echo "fetch   $path"
        git -C "$REFS/$path" fetch -q --depth 1 origin
        commit=$(git -C "$REFS/$path" rev-parse FETCH_HEAD)
        git -C "$REFS/$path" checkout -q --detach "$commit"
        lic=$(licence_of "$path")
        lsha=-
        [ "$lic" != - ] && lsha=$(sha256_of "$REFS/$path/$lic")
    elif [ "$(head_of "$path")" != "$commit" ]; then
        echo "pin     $path  -> ${commit:0:12}"
        if ! checkout "$path" "$commit"; then
            echo "        shallow fetch failed; re-cloning in full" >&2
            rm -rf "$REFS/$path"
            git clone -q "$url" "$REFS/$path"
            checkout "$path" "$commit" || { echo "FAIL $path" >&2; fail=1; }
        fi
    fi

    if [ "$lic" != - ] && [ -f "$REFS/$path/$lic" ]; then
        now=$(sha256_of "$REFS/$path/$lic")
        if [ "$now" != "$lsha" ]; then
            echo "LICENCE $path/$lic changed: $lsha -> $now (see docs/03-licensing.md)" >&2
            lsha=$now
        fi
    fi

    printf '%s\t%s\t%s\t%s\t%s\n' "$path" "$url" "$commit" "$lic" "$lsha" >>"$newlock"
done < <(lock_entries)

if [ "$update" = 1 ] || [ ${#want[@]} -gt 0 ]; then
    mv "$newlock" "$LOCK"
    echo "refs.lock rewritten"
fi

exit $fail
