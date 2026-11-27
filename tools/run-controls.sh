#!/usr/bin/env bash
# Run a style's controls (mutants) in parallel oracle slots.
#
#   tools/run-controls.sh <dir> <slot> [slot ...]
#
# <dir>/mutants.py lists the mutants: with no argument it prints their names, with a name it writes that mutant into
# rust/crates/terraria_rs/src/projectile.rs or tile_grid.rs (asserting the original text occurs exactly once). For each mutant this
# builds the library, starts an AI-only laboratory run in a free slot (the slot snapshots the library when it starts),
# waits for the snapshot, and restores the clean source before the next build. At the end the source is compared with
# the clean copy and the restored library is rebuilt. Laboratory env: PROJECTILE_SWEEP_TYPES=0 skips both sweeps.
set -uo pipefail
cd "$(dirname "$0")/.."
DIR="${1:?usage: $0 <dir> <slot> [slot ...]}"; shift
SLOTS=("$@"); [ "${#SLOTS[@]}" -gt 0 ] || { echo "no slots" >&2; exit 2; }
SRC=rust/crates/terraria_rs/src/projectile.rs
GRID=rust/crates/terraria_rs/src/tile_grid.rs
cp "$SRC" "$DIR/projectile.rs.clean"; cp "$GRID" "$DIR/tile_grid.rs.clean"
busy() { local d; d=$(readlink -f "runtime-slots/slot$1"); ps -eo pid,args | awk '/TerrariaServer\.bin\.x86_64/ && !/awk/ {print $1}' | while read -r p; do [ "$(readlink -f /proc/$p/cwd 2>/dev/null)" = "$d" ] && echo y; done; }
pids=()
for m in $(python3 "$DIR/mutants.py"); do
  slot=""
  while [ -z "$slot" ]; do
    for s in "${SLOTS[@]}"; do if [ -z "$(busy "$s")" ] && [ ! -e "$DIR/slot$s.lock" ]; then slot=$s; break; fi; done
    [ -z "$slot" ] && sleep 5
  done
  touch "$DIR/slot$slot.lock"
  python3 "$DIR/mutants.py" "$m" && (cd rust && cargo build --release 2>&1 | tail -1) > "$DIR/ctl-$m.build"
  ( PROJECTILE_SWEEP_TYPES=0 PROJECTILE_AI_ONLY=1 PROJECTILE_SHADOW=1 ORACLE_WAIT_CAP=1500 ORACLE_SLOT=$slot \
      systemd-inhibit --what=idle:sleep --who=oracle --why="control $m" \
      ./tools/run-oracle-server.sh Kingdom_of_Hoodlums "$DIR/ctl-$m.txt" 1 > "$DIR/ctl-$m.log" 2>&1
    rm -f "$DIR/slot$slot.lock" ) &
  pids+=("$!")
  until grep -q "\[run\] headless" "$DIR/ctl-$m.log" 2>/dev/null || ! kill -0 "${pids[-1]}" 2>/dev/null; do sleep 1; done
  cp "$DIR/projectile.rs.clean" "$SRC"; cp "$DIR/tile_grid.rs.clean" "$GRID"
done
wait
cmp -s "$DIR/projectile.rs.clean" "$SRC" && cmp -s "$DIR/tile_grid.rs.clean" "$GRID" && echo "source restored (cmp clean)" || echo "SOURCE NOT RESTORED"
(cd rust && cargo build --release 2>&1 | tail -1) > "$DIR/build-restored.txt"; echo "rebuilt: $(cat "$DIR/build-restored.txt")"
for m in $(python3 "$DIR/mutants.py"); do
  L=$(grep -o "reports/run-server-[0-9]*.log" "$DIR/ctl-$m.log" | head -1)
  echo "== $m mismatches=$(grep -ac MISMATCH "$L") cases: $(grep -a 'MISMATCH tick 0' "$L" | grep -o 'style[0-9]*-[a-zA-Z0-9-]*' | sort -u | tr '\n' ' ')"
done
