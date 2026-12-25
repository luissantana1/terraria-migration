#!/bin/bash
# Scripted capture of the native port (linked client, offscreen) for the compare against vanilla (plan 72, "10a vanilla-capture compare").
# Runs on a slot copy of the sandbox (never the real saves or ref-sandbox-1). The script (tools/capture/<scene>.script) is fed as
# window events through TRS_INPUT_SCRIPT (the real input path: trs_input -> input frame -> host), the named frames are written to
# <out>/<name>.png and the per-tick CSV (selected slot, held item type, itemAnimation as the host reports it and as the client draws it)
# to <out>/ticks.csv. usage: tools/capture-port.sh [surface|forest|cave] [out dir]   (default out: scratch-repro/visual/capture/port-<scene>)
set -u
MT=/home/luis/games/Terraria-port-decomp/terraria-migration
SCENE=${1:-surface}
OUT=${2:-$MT/scratch-repro/visual/capture/port-$SCENE}
WORLD=Kingdom_of_Hoodlums.wld
SLOT_RT=$MT/runtime-slots/${TRS_CAPTURE_SLOT:-capture}   # a second slot (and TRS_CAPTURE_PORT) runs beside the first (tools/spawn-diff.sh)
SLOT_SB=/home/luis/.cache/ref-sandbox-slots/${TRS_CAPTURE_SLOT:-capture}
PORT=${TRS_CAPTURE_PORT:-27197}
SCRIPT=$MT/tools/capture/$(case "$SCENE" in cave) echo cave;; death) echo death;; census) echo census;; arena) echo arena;; *) echo surface;; esac).script   # forest = the surface script away from the graveyard
[ -n "${SCRIPT_OVERRIDE:-}" ] && SCRIPT=$SCRIPT_OVERRIDE   # a trimmed script for quick runs
[ -e "$SCRIPT" ] || { echo "no script $SCRIPT"; exit 2; }
for f in "$MT/rust/target/release/trs_client" "$MT/rust/target/release/libterraria_rs.so" "$MT/build-server/TerrariaServer.exe"; do
  [ -e "$f" ] || { echo "missing $f (build first)"; exit 2; }
done
mkdir -p "$OUT" && rm -f "$OUT"/*.png "$OUT/ticks.csv" || exit 2
rm -rf "$SLOT_SB" && mkdir -p /home/luis/.cache/ref-sandbox-slots && cp -a /home/luis/.cache/ref-sandbox-1 "$SLOT_SB" || exit 2
mkdir -p "$SLOT_RT"
rsync -a --delete --exclude TerrariaServer.exe --exclude TerrariaServer.exe.config --exclude libterraria_rs.so "$MT/runtime/" "$SLOT_RT/" || exit 2
cp "$MT/rust/target/release/libterraria_rs.so" "$SLOT_RT/libterraria_rs.so" || exit 2
sed "s#target=\"[^\"]*libterraria_rs.so\"#target=\"$SLOT_RT/libterraria_rs.so\"#" "$MT/runtime/TerrariaServer.exe.config" > "$SLOT_RT/TerrariaServer.exe.config"
cp "${TRS_SERVER_EXE:-$MT/build-server/TerrariaServer.exe}" "$SLOT_RT/TerrariaServer.exe" || exit 2
# Plan 72, 10b-0a/0c: the host runs the native sim modules (the census set of the 10b-1 runs: player, NPC, projectile, sim phases
# and effects, items, recipes, loot, drops, shops, with the native tile grid shadowed). On by default since 10b-0c; NATIVE_SIM=0
# runs vanilla's managed code (the comparison baseline). SIM_EFFECTS=0 plays the effects in place instead of after the tick (the approved
# 2026-12-03 difference): use it to compare Main.rand draw for draw with NATIVE_SIM=0.
NATIVE_ENV=()
if [ "${NATIVE_SIM:-1}" = 1 ]; then
  NATIVE_ENV=(RUST_LIVE=1 PLAYER_LIVE=1 NPC_LIVE=1 NPC_FRAME_SIM=1 PROJECTILE_LIVE=1 SIM_LIVE=1 SIM_EFFECTS="${SIM_EFFECTS:-1}" ITEM_LIVE=1 ITEM_DEFAULTS_LIVE=1 RECIPE_LIVE=1 LOOT_LIVE=1 DROPS_LIVE=1 SHOPS_LIVE=1 TILE_GRID_SHADOW=1)
  echo "native sim: ${NATIVE_ENV[*]}"
fi
# Scene settings: the host helpers (teleport, strike) and the fixed hour (noon on the client's clock).
TP=""; STRIKE=""; KILL=""; EVENTS=""
if [ "$SCENE" = arena ]; then EVENTS="$SCRIPT"; fi   # the census arena: the script's events run on the host (plan 72 round 8)
if [ "$SCENE" = arena ]; then :; elif [ "$SCENE" = census ]; then TP=1400,238; STRIKE="${TRS_CAPTURE_STRIKE:-1212,3,1,3,2}"; KILL=471; elif [ "$SCENE" = death ]; then TP=1400,238; KILL=11; elif [ "$SCENE" = cave ]; then TP=1818,578; elif [ "$SCENE" = forest ]; then TP=1400,238; STRIKE="${TRS_CAPTURE_STRIKE:-1212,3,1,3,2}"; else STRIKE="${TRS_CAPTURE_STRIKE:-1212,3,1,3,2}"; fi
HOST_CMD="/usr/bin/env -u DISPLAY -u WAYLAND_DISPLAY MONO_IOMAP=all $SLOT_RT/TerrariaServer.bin.x86_64 -world $SLOT_SB/Worlds/$WORLD -savedirectory $SLOT_SB -port $((PORT - 19400)) -noupnp"
[ "${NATIVE_HOST:-1}" = 1 ] && HOST_CMD="${TRS_HOST_BIN:-$MT/rust/target/release/trs_host} -world $SLOT_SB/Worlds/$WORLD -savedirectory $SLOT_SB"
CLOCK=(TRS_TIME=12:00 TRS_LINKED_NOON=1); [ "${CAP_CLOCK:-}" = free ] && CLOCK=(-u TRS_TIME)   # free: the clock runs (daynight.script)
cd "$SLOT_RT" || exit 2
env "${CLOCK[@]}" "${NATIVE_ENV[@]}" TRS_INPUT_SCRIPT="$SCRIPT" TRS_GRAB_DIR="$OUT" TRS_TICK_LOG="$OUT/ticks.csv" \
  TRS_LINKED_TELEPORT="$TP" TRS_LINKED_STRIKE="$STRIKE" TRS_ITEM_SIZES=$MT/scratch-repro/item-sizes.txt TRS_DEBUG_LOG=1 TRS_LINKED_ACH_TICK=30 TRS_LINKED_KIT=capture TRS_SCRIPT_WARMUP=450 TRS_LINKED_KILL_TICK="$KILL" TRS_LINKED_EVENTS="$EVENTS" \
  TRS_SAVE_DIR=$SLOT_SB TRS_CONFIG=$SLOT_SB/config.json TRS_INPUT=1 TRS_HOST_PORT=$PORT TRS_WINDOW=1920x1018 TRS_FPS_CAP=${TRS_FPS_CAP:-0} \
  TRS_HOST_CMD="$HOST_CMD" \
  "$MT/rust/target/release/trs_client" > "$OUT/client.log" 2>&1
echo "client exited with code $? (log $OUT/client.log)"
ls "$OUT" | head -50
