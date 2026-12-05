#!/usr/bin/env bash
# Run a command in a memory-bounded user service.
#
# Full-corpus gates load large image and text files; without a cap a single
# damaged fixture can exhaust the desktop session.  The defaults mirror the
# recommended systemd-run invocation: 1.5 GiB RAM, no swap, and a hard
# runtime cap.
#
#   tools/with-memory-limit.sh cargo test
#   tools/with-memory-limit.sh tools/text-corpus.py --corpus ... --limit 400
#
# Override with TORCULAR_MEMORY_MAX (systemd units such as 1500M) and
# TORCULAR_RUNTIME_MAX (seconds).  Extra environment names can be forwarded
# with a comma-separated TORCULAR_LIMIT_ENV.
set -euo pipefail

if [[ $# -eq 0 ]]; then
    echo "usage: $0 <command> [args...]" >&2
    exit 2
fi

memory_max="${TORCULAR_MEMORY_MAX:-1500M}"
runtime_max="${TORCULAR_RUNTIME_MAX:-3600}"

if [[ -z "${TORCULAR_FORCE_ULIMIT:-}" ]] && command -v systemd-run >/dev/null 2>&1 && systemctl --user show-environment >/dev/null 2>&1; then
    args=(
        systemd-run
        --user
        --wait
        --pipe
        --quiet
        -p "MemoryMax=${memory_max}"
        -p "MemorySwapMax=0"
        -p "OOMScoreAdjust=1000"
        -p "RuntimeMaxSec=${runtime_max}"
        --working-directory="$PWD"
    )

    forward=(
        HOME PATH USER LOGNAME LANG LANGUAGE LC_ALL TERM TMPDIR
        XDG_RUNTIME_DIR CARGO_HOME RUSTUP_HOME CARGO_TARGET_DIR
        RUSTFLAGS RUST_BACKTRACE TORCULAR_SYSTEM_FONTS TORCULAR_FONT_DIRS
    )
    if [[ -n "${TORCULAR_LIMIT_ENV:-}" ]]; then
        IFS=',' read -r -a extra <<<"${TORCULAR_LIMIT_ENV}"
        forward+=("${extra[@]}")
    fi
    for name in "${forward[@]}"; do
        if [[ -n "${!name+x}" ]]; then
            args+=(--setenv="${name}=${!name}")
        fi
    done

    exec "${args[@]}" -- "$@"
fi

# Portable fallback for systems without a user systemd manager.  Address-space
# limits are less precise than cgroup memory limits, but still stop runaway
# allocations during tests.
echo "$0: using ulimit -v ${memory_max} (systemd-run unavailable or TORCULAR_FORCE_ULIMIT set)" >&2
case "${memory_max}" in
    *[Kk]) bytes=$(( ${memory_max%?} * 1024 )) ;;
    *[Mm]) bytes=$(( ${memory_max%?} * 1024 * 1024 )) ;;
    *[Gg]) bytes=$(( ${memory_max%?} * 1024 * 1024 * 1024 )) ;;
    *[Tt]) bytes=$(( ${memory_max%?} * 1024 * 1024 * 1024 * 1024 )) ;;
    *) bytes=${memory_max} ;;
esac
ulimit -v $(( bytes / 1024 )) || {
    echo "$0: cannot apply virtual-memory limit" >&2
    exit 1
}
exec "$@"
