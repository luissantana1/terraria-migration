#!/bin/bash
# Play the native Rust client with the Rust host (plan 75).
# Runs on a fresh copy of the sandbox in its own slot ("preview"); never the real saves or ref-sandbox-1.
# Settings (config.json) and saves go to that copy (TRS_SAVE_DIR, TRS_CONFIG), never ~/.local/share/Terraria.
# Close the window to stop; the host exits when the client disconnects.
# A second window beside it (to play together on one computer): SLOT=second PORT=27200.
# usage: [KEEP=1] [SLOT=name PORT=number] tools/run-native-preview.sh [world file name in the sandbox's Worlds folder]
set -u
MT=/home/luis/games/Terraria-port-decomp/terraria-migration
WORLD=${1:-Kingdom_of_Hoodlums.wld}
SLOT_SB=/home/luis/.cache/ref-sandbox-slots/${SLOT:=preview}
PORT=${PORT:-27199}

NEED=("$MT/rust/target/release/trs_client" "$MT/rust/target/release/trs_host" "$MT/rust/target/release/trs_server")
for f in "${NEED[@]}"; do
  [ -e "$f" ] || { echo "missing $f (build first)"; exit 2; }
done

# KEEP=1 plays on with what the last run saved, instead of a fresh copy of the sandbox.
[ "${KEEP:-0}" = 1 ] && [ -d "$SLOT_SB/Worlds" ] || { rm -rf "$SLOT_SB" && mkdir -p /home/luis/.cache/ref-sandbox-slots && cp -a /home/luis/.cache/ref-sandbox-1 "$SLOT_SB"; } || exit 2
[ -e "$SLOT_SB/Worlds/$WORLD" ] || { echo "no world $WORLD in the sandbox copy"; ls "$SLOT_SB/Worlds"; exit 2; }

echo "Starting the native client with the Rust host (world $WORLD, slot $SLOT, port $PORT)."
TRS_SAVE_DIR=$SLOT_SB TRS_CONFIG=$SLOT_SB/config.json TRS_INPUT=1 TRS_HOST_PORT=$PORT \
TRS_HOST_CMD="$MT/rust/target/release/trs_host -world $SLOT_SB/Worlds/$WORLD -savedirectory $SLOT_SB" \
  "$MT/rust/target/release/trs_client"
echo "client exited with code $?"
