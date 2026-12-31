#!/usr/bin/env bash
# Plan 74, 15-9b: makes a world in the native client the way a player does (scripted clicks on the title menu, no window), and plays it.
#   tools/new-world-check.sh [SCRIPT [OUT]]   pictures and logs in OUT (default scratch-repro/new-world). Default script: tools/capture/newworld.script.
# Runs on a fresh copy of the sandbox in its own slot; never the real saves or the sandbox itself. The host is the Rust one
# (rust/target/release/trs_host, or TRS_HOST_BIN).
# With the default script exit 0 means: the client made the world, the host opened it, and its file is the same as vanilla's
# (~/.cache/trs-worldgen-seeds/celebration, made by tools/worldgen-seeds.sh --make celebration). SLOT and PORT let runs go side by side.
set -uo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"; SCRIPT="$(realpath "${1:-$M/tools/capture/newworld.script}")"; OUT="$(realpath -m "${2:-$M/scratch-repro/new-world}")"
RT="$M/runtime-slots/${SLOT:=newworld}"; SB="$HOME/.cache/ref-sandbox-slots/$SLOT"; PORT=${PORT:-27190}
mkdir -p "$OUT" "$RT" "$HOME/.cache/ref-sandbox-slots"; rm -f "$OUT"/*.png "$OUT"/*.log; rm -rf "$SB"; cp -a "$HOME/.cache/ref-sandbox-1" "$SB" || exit 2
[ -n "${MODS:-}" ] && { mkdir -p "$SB/Mods" && cp -a "$MODS"/. "$SB/Mods/" || exit 2; }   # MODS=<folder of mods>, for the Mods menu (plan 82)
[ -n "${MODDED:-}" ] && { mkdir -p "$SB/Modded" && cp -a "$SB/Players" "$SB/Worlds" "$SB/Modded/" || exit 2; }   # MODDED=1: the characters and worlds of the Mods menu too
for w in ${DAMAGE:-}; do truncate -s 100000 "$SB/Worlds/$w"; done   # DAMAGE="a.wld b.wld": worlds that do not open
W="$(ls "$SB/Worlds" | grep '\.wld$' | head -1)"; ls "$SB/Worlds" > "$OUT/before.txt"
HOST="${TRS_HOST_BIN:-$M/rust/target/release/trs_host} -world $SB/Worlds/$W -savedirectory $SB"
cd "$RT" || exit 2
env TRS_MENU=1 TRS_SPLASH=quick TRS_SCRIPT_WARMUP=30 TRS_INPUT_SCRIPT="$SCRIPT" TRS_GRAB_DIR="$OUT" TRS_SAVE_DIR="$SB" TRS_CONFIG="$SB/config.json" TRS_INPUT=1 TRS_WINDOW=${WINDOW:-1280x720} TRS_FPS_CAP=60 TRS_HOST_PORT=$PORT \
  TRS_HOST_CMD="$HOST" \
  timeout 400 "${TRS_CLIENT_BIN:-$M/rust/target/release/trs_client}" > "$OUT/client.log" 2>&1
echo "client ended with $?"; grep -aE 'new world|no new world|host opens|did not open|live world|character selected|error|\[menu\] end' "$OUT/client.log" | head -30
ls "$SB/Worlds" | diff "$OUT/before.txt" - | grep '^>'
[ $# -eq 0 ] || exit 0
V="${WORLDGEN_DIR:-$HOME/.cache/trs-worldgen-seeds}/celebration/world.wld"; N="$(ls "$SB/Worlds" | diff "$OUT/before.txt" - | sed -n 's/^> //p' | grep '\.wld$' | head -1)"
[ -n "$N" ] && [ "$(grep -ac 'live world' "$OUT/client.log")" = 2 ] || { echo "no new world, or it did not open"; exit 1; }
[ -s "$V" ] || { echo "vanilla's file is not there: tools/worldgen-seeds.sh --make celebration"; exit 2; }
# The world was played and saved when the client ended: the file as it was made is the backup.
[ -e "$SB/Worlds/$N.bak" ] && N="$N.bak"
"$M/tools/world-file-compare.py" "$SB/Worlds/$N" "$V"
