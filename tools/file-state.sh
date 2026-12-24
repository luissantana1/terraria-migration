#!/usr/bin/env bash
# Plan 75, 15b-3: vanilla loads and saves worlds and characters; rust/target/release/game_file_check then does the same with the native code.
#   tools/file-state.sh NAME WORLD.wld PLAYER.plr      several triples: side by side, at most 3 hosts at a time
# Output: ${STATE_DIR:-~/.cache/trs-state}/files/NAME: state_*.bin, host.log, before/ (the copies both start from), vanilla/ (what vanilla saved).
# The native check works in save/, the folder the host saw. The given files are only read. Vanilla's managed code, no world is played.
set -euo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"; OUT="${STATE_DIR:-$HOME/.cache/trs-state}/files"
one() {
  local D="$OUT/$1" SLOT="state-files-$1" R=0; local RT="$M/runtime-slots/$SLOT" SB="$OUT/$1/save"
  [[ "$1" =~ ^[A-Za-z0-9_-]+$ ]] || { echo "bad name $1" >&2; return 2; }
  rm -rf "$D"; mkdir -p "$D/before/Worlds" "$D/before/Players" "$RT"
  cp "$2" "$D/before/Worlds/world.wld"; cp "$3" "$D/before/Players/player.plr"
  cp -r "$D/before" "$SB"
  rsync -a --delete --exclude TerrariaServer.exe --exclude TerrariaServer.exe.config --exclude libterraria_rs.so "$M/runtime/" "$RT/"
  cp "$M/rust/target/release/libterraria_rs.so" "$M/build-server/TerrariaServer.exe" "$RT/"
  sed "s#target=\"[^\"]*libterraria_rs.so\"#target=\"$RT/libterraria_rs.so\"#" "$M/runtime/TerrariaServer.exe.config" > "$RT/TerrariaServer.exe.config"
  cd "$RT"
  env -u DISPLAY -u WAYLAND_DISPLAY MONO_IOMAP=all STATE_DUMP="$D" STATE_DUMP_TICKS=load STATE_DUMP_RULES="$M/tools/worldgen-translate/state.txt" \
    STATE_WORLD="$SB/Worlds/world.wld" STATE_PLAYER="$SB/Players/player.plr" \
    timeout 170 "$RT/TerrariaServer.bin.x86_64" -savedirectory "$SB" < /dev/null > "$D/host.log" 2>&1 || R=$?
  grep -a '\[STATE\]' "$D/host.log" | sed "s/^/$1: /" || true
  mv "$SB" "$D/vanilla"; rm -rf "$RT"
  [ "$R" = 0 ] || { echo "$1: the host ended with $R; see $D/host.log" >&2; return 1; }
}
P=(); BAD=0
while [ $# -ge 3 ]; do
  one "$1" "$2" "$3" & P+=($!); shift 3
  if [ ${#P[@]} -ge 3 ]; then wait "${P[0]}" || BAD=1; P=("${P[@]:1}"); fi
done
for p in "${P[@]}"; do wait "$p" || BAD=1; done
exit $BAD
