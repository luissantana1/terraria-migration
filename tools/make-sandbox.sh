#!/usr/bin/env bash
# Makes the test saves ~/.cache/ref-sandbox-1 with the port itself, when they are not there: the character a2 and the small world Kingdom_of_Hoodlums.
#   tools/make-sandbox.sh      after the release build and tools/from-steam.sh; no window; about a minute
# They stand in for the first computer's own test saves (tools/pack-work.sh brings those): scripts run on them, but captures made there look different,
# and coordinates in some scripts of tools/capture/ belong to the old world.
set -euo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"; SB="$HOME/.cache/ref-sandbox-1"
[ ! -e "$SB" ] || { echo "$SB is there already: nothing done"; exit 0; }
B="$M/rust/target/release"; for p in terraria-rs trs_client trs_host; do [ -x "$B/$p" ] || { echo "build first: $p is missing"; exit 1; }; done
mkdir -p "$HOME/.cache"; T="$(mktemp -d "$HOME/.cache/make-sandbox.XXXXXX")"; trap 'rm -rf "$T"' EXIT; S="$T/save"; mkdir -p "$S/Players" "$S/Worlds" "$T/out" "$T/run"
click() { echo "$1 move $2 $3"; echo "$(($1 + 10)) mouse left down"; echo "$(($1 + 12)) mouse left up"; }
{ # Single Player; New, Create, the name; the character; New, Small, the seed, Create; then the list again
  click 12 640 248; click 62 808 650; click 112 740 534; echo "152 text a2"; echo "160 key enter down"; echo "162 key enter up"; echo "190 grab 1-characters"
  click 202 348 310; echo "240 grab 2-worlds"; click 252 808 650; click 292 475 321; click 312 610 274
  echo "340 text 1.1.1.0.801032830"; echo "346 key enter down"; echo "348 key enter up"; echo "370 grab 3-world"; click 380 770 534; echo "1500 grab 4-worlds"; echo "1510 end"; } > "$T/script"
"$B/terraria-rs" --menu-world "$T/menu.wld"; cd "$T/run"
env TRS_MENU=1 TRS_SPLASH=quick TRS_SCRIPT_WARMUP=30 TRS_INPUT_SCRIPT="$T/script" TRS_GRAB_DIR="$T/out" TRS_SAVE_DIR="$S" TRS_CONFIG="$S/config.json" TRS_INPUT=1 TRS_WINDOW=1280x720 \
  TRS_FPS_CAP=60 TRS_HOST_PORT="${PORT:-27193}" TRS_HOST_CMD="$B/trs_host -world $T/menu.wld -savedirectory $S" timeout 120 "$B/trs_client" > "$T/client.log" 2>&1 || true
W="$(find "$S/Worlds" -name '*.wld' | head -1)"
if [ -z "$W" ] || [ ! -s "$S/Players/a2.plr" ]; then K="$M/scratch-repro/make-sandbox"; mkdir -p "$K"; cp "$T"/out/*.png "$T/client.log" "$K/" 2> /dev/null || true; echo "it did not work; pictures and log: $K"; exit 1; fi
[ "$(basename "$W")" = Kingdom_of_Hoodlums.wld ] || mv "$W" "$S/Worlds/Kingdom_of_Hoodlums.wld"
mv "$S" "$SB"; echo "made: $SB"; find "$SB" -type f | sed "s#^$SB/#  #"
