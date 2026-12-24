#!/usr/bin/env bash
# Plan 74: the check of the native world generation passes. For every reference world in $WORLDGEN_DIR (default ~/.cache/trs-worldgen, made by
# tools/worldgen-dump.sh) each native pass runs from vanilla's state before it and must end in vanilla's state after it.
#   tools/worldgen-check.sh [--pass NAME]...      exit 0: everything same. Two worlds at a time.
# The worlds probe1 and probe2 test single shared methods instead of passes (15-2, csharp/worldgen/Probe.cs).
# --make first makes the nine standard worlds (about 9 minutes, 5.5 GB). Needed again when the method list in passes.txt or the dump program changes.
set -euo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"; D="${WORLDGEN_DIR:-$HOME/.cache/trs-worldgen}"
if [ "${1:-}" = --make ]; then
  shift
  printf '%s\n' 'small1 1234567' 'small2 987654' 'worthy for the worthy' 'remix dont dig up' 'party celebrationmk10' 'zenith get fixed boi' 'drunk 05162020' 'probe1 1234567' 'probe2 dont dig up' \
    | xargs -P 2 -d '\n' -I{} bash -c 'l="$1"; case "$l" in probe*) export WORLDGEN_CALLS="$2/rust/crates/trs_worldgen/src/generated/calls.txt";; esac; "$2/tools/worldgen-dump.sh" "${l%% *}" "${l#* }"' _ {} "$M"
fi
"$M/tools/worldgen-translate/run.sh" --check
(cd "$M/rust" && cargo build --release -q -p trs_worldgen 2>/dev/null) || { echo "the crate does not build" >&2; exit 2; }
find "$D" -mindepth 2 -maxdepth 2 -name manifest.txt -printf '%h\0' | sort -z | xargs -0 -r -P 2 -I{} bash -c '
  d="$1"; shift; o="$("$@" "$d" 2>&1)" && echo "$(basename "$d"): $(tail -1 <<<"$o")" || { echo "$(basename "$d"): NOT THE SAME"; grep -v "^same" <<<"$o"; exit 1; }' _ {} "$M/rust/target/release/worldgen_check" "$@"
