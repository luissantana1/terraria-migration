#!/usr/bin/env bash
# Plan 75, 15b-2: writes the C# host's states without a world, for rust/target/release/game_start_check (about 10 s, two hosts side by side).
#   tools/start-state.sh        Output: ${STATE_DIR:-~/.cache/trs-state}/
#     start/state_000   every class has started      start/state_001        and `Main.Initialize_Entities` has run
#                                                    initialize/state_001   vanilla's whole `Main.Initialize` has run
# Vanilla's managed code (nothing native), slots of their own, empty save folders; the real saves are not touched.
set -euo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"; OUT="${STATE_DIR:-$HOME/.cache/trs-state}"
one() { # start | initialize
  local D="$OUT/$1" SLOT="state-$1" R=0; local RT="$M/runtime-slots/$SLOT" SB="$HOME/.cache/ref-sandbox-slots/$SLOT"
  mkdir -p "$D" "$RT" "$SB"; find "$D" -maxdepth 1 -type f \( -name 'state_*' -o -name host.log \) -delete
  rsync -a --delete --exclude TerrariaServer.exe --exclude TerrariaServer.exe.config --exclude libterraria_rs.so "$M/runtime/" "$RT/"
  cp "$M/rust/target/release/libterraria_rs.so" "$M/build-server/TerrariaServer.exe" "$RT/"
  sed "s#target=\"[^\"]*libterraria_rs.so\"#target=\"$RT/libterraria_rs.so\"#" "$M/runtime/TerrariaServer.exe.config" > "$RT/TerrariaServer.exe.config"
  cd "$RT"
  env -u DISPLAY -u WAYLAND_DISPLAY MONO_IOMAP=all STATE_DUMP="$D" STATE_DUMP_TICKS="$1" STATE_DUMP_RULES="$M/tools/worldgen-translate/state.txt" \
    timeout 100 "$RT/TerrariaServer.bin.x86_64" -savedirectory "$SB" < /dev/null > "$D/host.log" 2>&1 || R=$?
  grep -a '\[STATE\]' "$D/host.log" | sed "s/^/$1: /" || true
  [ "$R" = 0 ] || { echo "the host ended with $R; see $D/host.log" >&2; return 1; }
}
one start & A=$!; one initialize & B=$!
wait $A; wait $B
