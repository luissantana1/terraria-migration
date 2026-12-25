#!/usr/bin/env bash
# Plan 74: the check of the native world generation passes. For every reference world in $WORLDGEN_DIR (default ~/.cache/trs-worldgen, made by
# tools/worldgen-dump.sh) each native pass runs from vanilla's state before it and must end in vanilla's state after it.
#   tools/worldgen-check.sh [--pass NAME]...      exit 0: everything same. Four worlds at a time.
# The worlds probe1 and probe2 test single shared methods instead of passes (15-2, reference/worldgen/Probe.cs).
# The start is checked too: from data/base.bin and the player's choices alone, then all passes in a row up to the first that is not native.
# dual1 and dual2 have the secret seed "dual dungeons" (a pass and a dungeon layout of their own).
# --make first makes the twelve standard worlds (about 11 minutes, 7.7 GB). Needed again when the method list in passes.txt or the dump program changes.
# --people only makes people.txt again (who lives in each world; about 2 minutes, the states stay); --make writes it too.
set -euo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"; D="${WORLDGEN_DIR:-$HOME/.cache/trs-worldgen}"
# Size, name, seed; `#N`: the number that text stood for (a special seed draws a new one each time).
WORLDS=('1 small1 1234567' '1 zenith#1613727142 get fixed boi' '1 worthy#2077495708 for the worthy' '1 remix#1943548172 dont dig up' '1 party#839578280 celebrationmk10' '1 small2 987654' '1 drunk#653037142 05162020' '2 medium1 424242' '1 probe1 1234567' '1 probe2#787001856 dont dig up' '1 dual1 1234567' '1 dual2 777')
if [ "${1:-}" = --people ]; then
  shift
  T="$(mktemp -d "$HOME/.cache/worldgen-people.XXXXXX")"; trap 'rm -rf "${T:?}"' EXIT
  printf '%s\n' "${WORLDS[@]}" | grep -v ' probe' | xargs -P 4 -d '\n' -I{} bash -c '
    read -r z n s <<<"$1"; [[ "$n" != *#* ]] || export WORLDGEN_NUMBER="${n#*#}"; n="${n%#*}"; [[ "$n" != dual* ]] || export WORLDGEN_SECRET=dualDungeons
    WORLDGEN_PEOPLE=1 WORLDGEN_DIR="$2" "$3/tools/worldgen-dump.sh" "$n" "$s" "$z"
    cmp "$4/$n/manifest.txt" "$2/$n/manifest.txt" && cp "$2/$n/people.txt" "$4/$n/people.txt"' _ {} "$T" "$M" "$D"
fi
if [ "${1:-}" = --make ]; then
  shift
  printf '%s\n' "${WORLDS[@]}" \
    | xargs -P 3 -d '\n' -I{} bash -c 'read -r z n s <<<"$1"; [[ "$n" != *#* ]] || export WORLDGEN_NUMBER="${n#*#}"; n="${n%#*}"; case "$n" in probe*) export WORLDGEN_CALLS="$2/rust/crates/trs_worldgen/src/generated/calls.txt";; dual*) export WORLDGEN_SECRET=dualDungeons;; esac; "$2/tools/worldgen-dump.sh" "$n" "$s" "$z"' _ {} "$M"
fi
"$M/tools/worldgen-translate/run.sh" --check
(cd "$M/rust" && cargo build --release -q -p trs_worldgen 2>/dev/null) || { echo "the crate does not build" >&2; exit 2; }
find "$D" -mindepth 2 -maxdepth 2 -name manifest.txt -printf '%h\0' | sort -z | xargs -0 -r -P 4 -I{} bash -c '
  d="$1"; shift; o="$("$@" "$d" 2>&1)" && echo "$(basename "$d"): $(tail -1 <<<"$o")" || { echo "$(basename "$d"): NOT THE SAME"; grep -v "^same" <<<"$o"; exit 1; }' _ {} "$M/rust/target/release/worldgen_check" "$@"
