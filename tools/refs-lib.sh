# Shared helpers for refresh-refs.sh / check-refs.sh.  Sourced, not executed.
#
# refs.lock format: one tab-separated record per line, '#' starts a comment.
#
#   <path>  <url>  <commit>  <licence-file>  <sha256-of-licence-file>
#
# <path> is relative to refs/.  <licence-file> is relative to the reference
# root and may be '-' when the tree has no single top-level licence file (the
# licence is then recorded in docs/03-licensing.md only).

ROOT=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
LOCK=$ROOT/refs.lock
REFS=${TORCULAR_REFS:-$ROOT/../refs}
MANIFEST=$ROOT/tools/refs.manifest

# Records, without comments or blank lines.
lock_entries() {
    [ -f "$LOCK" ] || { echo "missing $LOCK" >&2; return 1; }
    awk '!/^[[:space:]]*(#|$)/' "$LOCK"
}

manifest_entries() {
    [ -f "$MANIFEST" ] || { echo "missing $MANIFEST" >&2; return 1; }
    awk '!/^[[:space:]]*(#|$)/' "$MANIFEST"
}

# field <record> <n>  -- 1-based tab field.
field() { printf '%s\n' "$1" | cut -f"$2"; }

sha256_of() { sha256sum "$1" | cut -d' ' -f1; }

head_of() { git -C "$REFS/$1" rev-parse HEAD 2>/dev/null; }

# Normalise the GitHub SSH form to HTTPS so a fresh checkout works without an
# SSH key.  Other URLs are left alone.
normalize_url() {
    case $1 in
        git@github.com:*) printf 'https://github.com/%s' "${1#git@github.com:}" ;;
        ssh://git@github.com/*) printf 'https://github.com/%s' "${1#ssh://git@github.com/}" ;;
        *) printf '%s' "$1" ;;
    esac
}

# First existing licence file, or '-'.
licence_of() {
    local d=$REFS/$1 f
    for f in LICENSE LICENSE.md LICENSE.txt LICENCE COPYING COPYING.LESSER \
             COPYING.txt LICENSE-MIT LICENSE-APACHE LICENSE_MIT LICENSE_APACHE \
             License.txt license.txt; do
        [ -f "$d/$f" ] && { printf '%s' "$f"; return; }
    done
    printf '%s' '-'
}

# Two reference trees carry pre-existing local patches from the old flat
# layout.  They are intentionally exempt from the clean-worktree check; the
# patch itself is part of the working copy, not a pin drift.
dirty_exempt() {
    case $1 in
        layout/embed-pdf-viewer|misc/tree-sitter-language-pack) return 0 ;;
        *) return 1 ;;
    esac
}

# resolve <url> <ref>  -- print the commit a ref points at, without a work tree.
resolve() {
    git ls-remote "$1" "$2" 2>/dev/null | cut -f1 | head -1
}
