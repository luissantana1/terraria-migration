#!/usr/bin/env bash
# Plan 75, 15b-0: plays a world on the C# host with the native client (no window) and writes the host's whole state at some ticks.
#   tools/state-dump.sh NAME [WORLD.wld] [TICKS]   default: the sandbox's Kingdom_of_Hoodlums.wld, ticks 60,360
# Output: ${STATE_DIR:-~/.cache/trs-state}/NAME/state_NNN.bin and client.log. Check them with rust/target/release/game_state_check DIR.
# SCRIPT=FILE: the input and events of a scene in tools/capture (default arena.script). NATIVE_SIM=0: vanilla's managed code on the host.
# SLOT and PORT let runs go side by side. Works on a fresh copy of the sandbox; never the real saves or the sandbox itself.
set -euo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"; N="${1:?name}"; W="${2:-}"; TICKS="${3:-60,360}"
[[ "$N" =~ ^[A-Za-z0-9_-]+$ ]] || { echo "bad name" >&2; exit 2; }
SLOT="${SLOT:-state-$N}"; PORT="${PORT:-27196}"; D="${STATE_DIR:-$HOME/.cache/trs-state}/$N"; SCRIPT="$(realpath "${SCRIPT:-$M/tools/capture/arena.script}")"
RT="$M/runtime-slots/$SLOT"; SB="$HOME/.cache/ref-sandbox-slots/$SLOT"
mkdir -p "$D" "$RT" "$HOME/.cache/ref-sandbox-slots"; find "$D" -maxdepth 1 -type f \( -name 'state_*' -o -name client.log \) -delete
rm -rf "$SB"; cp -a "$HOME/.cache/ref-sandbox-1" "$SB"
WORLD="$SB/Worlds/Kingdom_of_Hoodlums.wld"; [ -z "$W" ] || { WORLD="$SB/Worlds/state.wld"; cp "$W" "$WORLD"; }
rsync -a --delete --exclude TerrariaServer.exe --exclude TerrariaServer.exe.config --exclude libterraria_rs.so "$M/runtime/" "$RT/"
cp "$M/rust/target/release/libterraria_rs.so" "$M/build-server/TerrariaServer.exe" "$RT/"
sed "s#target=\"[^\"]*libterraria_rs.so\"#target=\"$RT/libterraria_rs.so\"#" "$M/runtime/TerrariaServer.exe.config" > "$RT/TerrariaServer.exe.config"
E=(RUST_LIVE=1 PLAYER_LIVE=1 NPC_LIVE=1 NPC_FRAME_SIM=1 PROJECTILE_LIVE=1 SIM_LIVE=1 SIM_EFFECTS="${SIM_EFFECTS:-1}" ITEM_LIVE=1 ITEM_DEFAULTS_LIVE=1 RECIPE_LIVE=1 LOOT_LIVE=1 DROPS_LIVE=1 SHOPS_LIVE=1 TILE_GRID_SHADOW=1)
[ "${NATIVE_SIM:-1}" = 1 ] || E=()
cd "$RT"; R=0
env "${E[@]}" STATE_DUMP="$D" STATE_DUMP_TICKS="$TICKS" STATE_DUMP_RULES="$M/tools/worldgen-translate/state.txt" TRS_INPUT_SCRIPT="$SCRIPT" TRS_LINKED_EVENTS="$SCRIPT" TRS_GRAB_DIR="$D" TRS_SCRIPT_WARMUP=30 \
  TRS_SAVE_DIR="$SB" TRS_CONFIG="$SB/config.json" TRS_INPUT=1 TRS_WINDOW=640x360 TRS_FPS_CAP=60 TRS_HOST_PORT="$PORT" \
  TRS_HOST_CMD="/usr/bin/env -u DISPLAY -u WAYLAND_DISPLAY MONO_IOMAP=all $RT/TerrariaServer.bin.x86_64 -world $WORLD -savedirectory $SB -port $((PORT - 19400)) -noupnp" \
  timeout "${LIMIT:-150}" "$M/rust/target/release/trs_client" > "$D/client.log" 2>&1 || R=$?
grep -a '\[STATE\]' "$D/client.log" || { echo "no state written (client exit $R); see $D/client.log" >&2; tail -5 "$D/client.log" >&2; exit 1; }
