#!/bin/bash
# Scripted capture of the native port (linked client, offscreen) for the compare against vanilla (plan 72, "10a vanilla-capture compare").
# Runs on a slot copy of the sandbox (never the real saves or ref-sandbox-1). The script (tools/capture/<scene>.script) is fed as
# window events through TRS_INPUT_SCRIPT (the real input path: trs_input -> input frame -> host), the named frames are written to
# <out>/<name>.png and the per-tick CSV (selected slot, held item type, itemAnimation as the host reports it and as the client draws it)
# to <out>/ticks.csv. usage: tools/capture-port.sh [surface|forest|cave] [out dir]   (default out: scratch-repro/visual/capture/port-<scene>)
set -u
MT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SCENE=${1:-surface}
OUT=${2:-$MT/scratch-repro/visual/capture/port-$SCENE}
WORLD=Kingdom_of_Hoodlums.wld
SLOT_RT=$MT/runtime-slots/${TRS_CAPTURE_SLOT:-capture}   # a second slot (and TRS_CAPTURE_PORT) runs beside the first
SLOT_SB=$HOME/.cache/ref-sandbox-slots/${TRS_CAPTURE_SLOT:-capture}
PORT=${TRS_CAPTURE_PORT:-27197}
SCRIPT=$MT/tools/capture/$(case "$SCENE" in cave) echo cave;; death) echo death;; census) echo census;; arena) echo arena;; *) echo surface;; esac).script   # forest = the surface script away from the graveyard
[ -n "${SCRIPT_OVERRIDE:-}" ] && SCRIPT=$SCRIPT_OVERRIDE   # a trimmed script for quick runs
[ -e "$SCRIPT" ] || { echo "no script $SCRIPT"; exit 2; }
CLIENT="${TRS_CLIENT_BIN:-$MT/rust/target/release/trs_client}"   # TRS_CLIENT_BIN, TRS_HOST_BIN: other builds of them
for f in "$CLIENT" "${TRS_HOST_BIN:-$MT/rust/target/release/trs_host}"; do
  [ -e "$f" ] || { echo "missing $f (build first)"; exit 2; }
done
mkdir -p "$OUT" && rm -f "$OUT"/*.png "$OUT/ticks.csv" || exit 2
rm -rf "$SLOT_SB" && mkdir -p $HOME/.cache/ref-sandbox-slots && cp -a $HOME/.cache/ref-sandbox-1 "$SLOT_SB" || exit 2
if [ -n "${TRS_CAPTURE_MODS:-}" ]; then mkdir -p "$SLOT_SB/Mods" && cp -a "$TRS_CAPTURE_MODS"/. "$SLOT_SB/Mods/" || exit 2; fi   # a folder of mods (plan 82)
if [ -n "${TRS_CAPTURE_SAVES:-}" ]; then cp -a "$TRS_CAPTURE_SAVES"/. "$SLOT_SB/" || exit 2; fi   # saves of our own over the copy
GAME=$SLOT_SB; if [ -n "${TRS_CAPTURE_MODS:-}" ]; then GAME=$SLOT_SB/Modded; mkdir -p "$GAME" && mv "$SLOT_SB/Players" "$SLOT_SB/Worlds" "$GAME/" || exit 2; fi   # mods are read for the saves in Modded only
mkdir -p "$SLOT_RT" || exit 2
TP=""; STRIKE=""; KILL=""; EVENTS=""
if [ "$SCENE" = arena ]; then EVENTS="$SCRIPT"; fi   # the census arena: the script's events run on the host (plan 72 round 8)
if [ "$SCENE" = arena ]; then :; elif [ "$SCENE" = census ]; then TP=1400,238; STRIKE="${TRS_CAPTURE_STRIKE:-1212,3,1,3,2}"; KILL=471; elif [ "$SCENE" = death ]; then TP=1400,238; KILL=11; elif [ "$SCENE" = cave ]; then TP=1818,578; elif [ "$SCENE" = forest ]; then TP=1400,238; STRIKE="${TRS_CAPTURE_STRIKE:-1212,3,1,3,2}"; else STRIKE="${TRS_CAPTURE_STRIKE:-1212,3,1,3,2}"; fi
HOST_CMD="${TRS_HOST_BIN:-$MT/rust/target/release/trs_host} -world $GAME/Worlds/$WORLD -savedirectory $GAME"
CLOCK=(TRS_TIME=12:00 TRS_LINKED_NOON=1); [ "${CAP_CLOCK:-}" = free ] && CLOCK=(-u TRS_TIME)   # free: the clock runs (daynight.script)
cd "$SLOT_RT" || exit 2
env "${CLOCK[@]}" TRS_INPUT_SCRIPT="$SCRIPT" TRS_GRAB_DIR="$OUT" TRS_TICK_LOG="$OUT/ticks.csv" \
  TRS_LINKED_TELEPORT="$TP" TRS_LINKED_STRIKE="$STRIKE" TRS_ITEM_SIZES=$MT/scratch-repro/item-sizes.txt TRS_DEBUG_LOG=1 TRS_LINKED_ACH_TICK=30 TRS_LINKED_KIT=capture TRS_SCRIPT_WARMUP=450 TRS_LINKED_KILL_TICK="$KILL" TRS_LINKED_EVENTS="$EVENTS" \
  TRS_SAVE_DIR=$SLOT_SB TRS_CONFIG=$SLOT_SB/config.json TRS_INPUT=1 TRS_HOST_PORT=$PORT TRS_WINDOW=1920x1018 TRS_FPS_CAP=${TRS_FPS_CAP:-0} \
  TRS_HOST_CMD="$HOST_CMD" \
  "$CLIENT" > "$OUT/client.log" 2>&1
echo "client exited with code $? (log $OUT/client.log)"
ls "$OUT" | head -50
