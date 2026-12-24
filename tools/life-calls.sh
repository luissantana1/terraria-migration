#!/usr/bin/env bash
# Plan 75, 15b-4: vanilla mines, builds, converts, grows and updates a loaded world (csharp/common/PortDiag/StateLife.cs), the native code repeats every
# call and must end in the same state, random stream included. About a minute; the worlds run side by side, at most 3 hosts at a time.
#   tools/life-calls.sh [--compare] NAME WORLD.wld PLAYER.plr [NAME WORLD PLAYER ...]      --compare: only compare with what was recorded last
# SEED=N: other choices. Output: ${STATE_DIR:-~/.cache/trs-state}/life/NAME (1-2 GB each; delete them when done). Worlds and characters are copied, never written.
# Needs tools/build-server.sh and `cargo build --release -p trs_game`.
set -euo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"; OUT="${STATE_DIR:-$HOME/.cache/trs-state}/life"; ONLY=0
[ "${1:-}" != --compare ] || { ONLY=1; shift; }
one() {
  local D="$OUT/$1" SLOT="state-life-$1" R=0; local RT="$M/runtime-slots/$SLOT" SB="$OUT/$1/save"
  [[ "$1" =~ ^[A-Za-z0-9_-]+$ ]] || { echo "bad name $1" >&2; return 2; }
  if [ $ONLY = 0 ]; then
    rm -rf "$D"; mkdir -p "$SB/Worlds" "$SB/Players" "$RT"; cp "$2" "$SB/Worlds/world.wld"; cp "$3" "$SB/Players/player.plr"
    rsync -a --delete --exclude TerrariaServer.exe --exclude TerrariaServer.exe.config --exclude libterraria_rs.so "$M/runtime/" "$RT/"
    cp "$M/rust/target/release/libterraria_rs.so" "$M/build-server/TerrariaServer.exe" "$RT/"
    sed "s#target=\"[^\"]*libterraria_rs.so\"#target=\"$RT/libterraria_rs.so\"#" "$M/runtime/TerrariaServer.exe.config" > "$RT/TerrariaServer.exe.config"
    ( cd "$RT"; env -u DISPLAY -u WAYLAND_DISPLAY MONO_IOMAP=all STATE_DUMP="$D" STATE_DUMP_TICKS=load STATE_SCENE=living STATE_SEED="${SEED:-12345}" STATE_STOP="${STOP:--1}" \
      STATE_DUMP_RULES="$M/tools/worldgen-translate/state.txt" STATE_WORLD="$SB/Worlds/world.wld" STATE_PLAYER="$SB/Players/player.plr" \
      timeout "${LIMIT:-400}" "$RT/TerrariaServer.bin.x86_64" -savedirectory "$SB" < /dev/null > "$D/host.log" 2>&1 ) || R=$?
    rm -rf "$RT" "$SB"
    [ "$R" = 0 ] && [ -f "$D/calls.txt" ] || { echo "$1: the host ended with $R at: $(cat "$D/at.txt" 2>/dev/null); see $D/host.log" >&2; return 1; }
    grep -a '\[SCENE\]' "$D/host.log" | sed "s/^/$1: /" | tail -1 || true
  fi
  timeout 400 "$M/rust/target/release/game_calls_check" "$D" > "$D/check.txt" 2>&1 || R=$?
  sed "s/^/$1: /" "$D/check.txt" | grep -a 'group\|calls the same\|outside a call' || true
  if [ $R = 0 ] && timeout 400 "$M/rust/target/release/game_calls_check" "$D" --mistake > /dev/null 2>&1; then echo "$1: a missing block was NOT noticed" >&2; return 1; fi
  return $R
}
P=(); BAD=0
while [ $# -ge 3 ]; do
  one "$1" "$2" "$3" & P+=($!); shift 3
  if [ ${#P[@]} -ge 3 ]; then wait "${P[0]}" || BAD=1; P=("${P[@]:1}"); fi
done
for p in "${P[@]}"; do wait "$p" || BAD=1; done
exit $BAD
