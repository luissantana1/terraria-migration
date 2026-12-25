#!/bin/bash
# Play the native Rust client with the Rust host (plan 75, 15b-10). NATIVE_HOST=0: with the headless C# host, as before (plan 72, step 10a).
# Runs on a fresh copy of the sandbox in its own slot ("preview"); never the real saves or ref-sandbox-1.
# Settings (config.json) and saves go to that copy (TRS_SAVE_DIR, TRS_CONFIG), never ~/.local/share/Terraria.
# Input is on (TRS_INPUT=1) so the character can move; the default stays off until the user's PLAYTEST_9 checks.
# The C# host runs the native sim modules (plan 72, 10b-0c, the user's OK 2026-12-20); NATIVE_SIM=0 runs vanilla's managed code instead.
# Close the window to stop; the host exits when the client disconnects.
# usage: tools/run-native-preview.sh [world file name in the sandbox's Worlds folder]
set -u
MT=/home/luis/games/Terraria-port-decomp/terraria-migration
WORLD=${1:-Kingdom_of_Hoodlums.wld}
SLOT_RT=$MT/runtime-slots/preview
SLOT_SB=/home/luis/.cache/ref-sandbox-slots/preview
PORT=27199

NEED=("$MT/rust/target/release/trs_client" "$MT/rust/target/release/trs_host")
[ "${NATIVE_HOST:-1}" = 0 ] && NEED=("$MT/rust/target/release/trs_client" "$MT/rust/target/release/libterraria_rs.so" "$MT/build-server/TerrariaServer.exe")
for f in "${NEED[@]}"; do
  [ -e "$f" ] || { echo "missing $f (build first)"; exit 2; }
done

# KEEP=1 plays on with what the last run saved, instead of a fresh copy of the sandbox.
[ "${KEEP:-0}" = 1 ] && [ -d "$SLOT_SB/Worlds" ] || { rm -rf "$SLOT_SB" && mkdir -p /home/luis/.cache/ref-sandbox-slots && cp -a /home/luis/.cache/ref-sandbox-1 "$SLOT_SB"; } || exit 2
[ -e "$SLOT_SB/Worlds/$WORLD" ] || { echo "no world $WORLD in the sandbox copy"; ls "$SLOT_SB/Worlds"; exit 2; }

if [ "${NATIVE_HOST:-1}" != 0 ]; then
  echo "Starting the native client with the Rust host (world $WORLD, slot preview, port $PORT)."
  TRS_SAVE_DIR=$SLOT_SB TRS_CONFIG=$SLOT_SB/config.json TRS_INPUT=1 TRS_HOST_PORT=$PORT \
  TRS_HOST_CMD="$MT/rust/target/release/trs_host -world $SLOT_SB/Worlds/$WORLD -savedirectory $SLOT_SB" \
    "$MT/rust/target/release/trs_client"
  echo "client exited with code $?"
  exit
fi

mkdir -p "$SLOT_RT"
rsync -a --delete --exclude TerrariaServer.exe --exclude TerrariaServer.exe.config --exclude libterraria_rs.so "$MT/runtime/" "$SLOT_RT/" || exit 2
cp "$MT/rust/target/release/libterraria_rs.so" "$SLOT_RT/libterraria_rs.so" || exit 2
sed "s#target=\"[^\"]*libterraria_rs.so\"#target=\"$SLOT_RT/libterraria_rs.so\"#" "$MT/runtime/TerrariaServer.exe.config" > "$SLOT_RT/TerrariaServer.exe.config"
grep -q "target=\"$SLOT_RT/libterraria_rs.so\"" "$SLOT_RT/TerrariaServer.exe.config" || exit 2
cp "$MT/build-server/TerrariaServer.exe" "$SLOT_RT/TerrariaServer.exe" || exit 2

NATIVE_ENV=()
if [ "${NATIVE_SIM:-1}" = 1 ]; then
  NATIVE_ENV=(RUST_LIVE=1 PLAYER_LIVE=1 NPC_LIVE=1 NPC_FRAME_SIM=1 PROJECTILE_LIVE=1 SIM_LIVE=1 SIM_EFFECTS=1 ITEM_LIVE=1 ITEM_DEFAULTS_LIVE=1 RECIPE_LIVE=1 LOOT_LIVE=1 DROPS_LIVE=1 SHOPS_LIVE=1 TILE_GRID_SHADOW=1)
fi
echo "native sim: ${NATIVE_SIM:-1}"

cd "$SLOT_RT" || exit 2
echo "Starting the native client linked to the host (world $WORLD, slot preview, port $PORT)."
env "${NATIVE_ENV[@]}" TRS_SAVE_DIR=$SLOT_SB TRS_CONFIG=$SLOT_SB/config.json TRS_INPUT=1 TRS_HOST_PORT=$PORT \
TRS_HOST_CMD="/usr/bin/env -u DISPLAY -u WAYLAND_DISPLAY MONO_IOMAP=all $SLOT_RT/TerrariaServer.bin.x86_64 -world $SLOT_SB/Worlds/$WORLD -savedirectory $SLOT_SB -port 7799 -noupnp" \
  "$MT/rust/target/release/trs_client"
echo "client exited with code $?"
