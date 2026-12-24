#!/usr/bin/env bash
# Plan 74, 15-8: whole worlds of the special and secret seeds, native against vanilla. Since 15-9 the world file too, byte for byte. Only the start and the finished world are kept of each
# ($WORLDGEN_DIR, default ~/.cache/trs-worldgen-seeds); vanilla's random fingerprint after each pass names the first pass that goes another way.
#   tools/worldgen-seeds.sh [--make] [NAME]...    exit 0: everything same. --make makes the worlds that are missing (three at a time, about 1 minute each).
# To look into one: tools/worldgen-dump.sh with the same settings writes every state, and worldgen_check compares pass by pass.
set -euo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"; export WORLDGEN_DIR="${WORLDGEN_DIR:-$HOME/.cache/trs-worldgen-seeds}"; mkdir -p "$WORLDGEN_DIR"
# Name, size, seed as a number, special seeds, secret seeds (- for none), game mode (0 classic, 1 expert, 2 master, 3 journey).
LIST=(); n=4100
add() { n=$((n + 7)); LIST+=("$1 $2 $n $3 $4 ${5:-0}"); }
for s in notthebees notraps theconstant skyblock fortheworthy drunk remix celebration; do add "$s" 1 "$s" -; done
for s in paintEverythingGray paintEverythingNegative coatEverythingEcho coatEverythingIlluminant noSurface extraLivingTrees extraFloatingIslands errorWorld graveyardBloodmoonStart \
  surfaceIsInSpace rainsForAYear biggerAbandonedHouses randomSpawn addTeleporters startInHardmode noInfection hallowOnTheSurface worldIsInfected surfaceIsMushrooms surfaceIsDesert \
  pooEverywhere noSpiderCaves actuallyNoTraps rainbowStuff digExtraHoles roundLandmasses extraLiquid portalGunInChests worldIsFrozen halloweenGen endlessHalloween endlessChristmas \
  vampirism teamBasedSpawns dualDungeons moreLightning noLightning; do add "$s" 1 - "$s"; done
add mix-sky-bees 1 skyblock,notthebees -
add mix-sky-remix 1 skyblock,remix addTeleporters,extraLiquid
add mix-constant-drunk 1 theconstant,drunk surfaceIsDesert,roundLandmasses
add mix-worthy-traps 1 fortheworthy,notraps noSurface,surfaceIsMushrooms
add mix-remix-bees 1 remix,notthebees worldIsFrozen,teamBasedSpawns
add mix-colours 1 - paintEverythingGray,paintEverythingNegative,coatEverythingEcho,coatEverythingIlluminant
add mix-error 1 - errorWorld,coatEverythingEcho,extraLivingTrees,extraFloatingIslands
add mix-space 1 - surfaceIsInSpace,teamBasedSpawns,noSpiderCaves,rainbowStuff
add mix-infected 1 drunk worldIsInfected,startInHardmode,hallowOnTheSurface
add mix-round 1 - roundLandmasses,teamBasedSpawns,noSurface,digExtraHoles
add mix-dual-sky 1 skyblock dualDungeons,pooEverywhere
add mix-dual-remix 1 remix,drunk dualDungeons,vampirism,errorWorld
add mix-zenith-secret 1 zenith extraLiquid,biggerAbandonedHouses,portalGunInChests
add medium-skyblock 2 skyblock -
add medium-bees 2 notthebees -
add medium-mix 2 celebration,theconstant extraLivingTrees,surfaceIsMushrooms,randomSpawn
add large 3 - -
add graves-expert 1 theconstant,drunk - 1
add graves-master 1 theconstant,fortheworthy graveyardBloodmoonStart,surfaceIsDesert 2
add graves-journey 1 - graveyardBloodmoonStart,noSurface,surfaceIsDesert 3
add mix-santa 1 - worldIsFrozen,endlessChristmas,extraLivingTrees
add mix-santa-error 1 drunk worldIsFrozen,endlessChristmas,errorWorld
MAKE=; [ "${1:-}" != --make ] || { MAKE=1; shift; }
if [ $# -gt 0 ]; then W=(); for l in "${LIST[@]}"; do for a in "$@"; do [ "${l%% *}" != "$a" ] || W+=("$l"); done; done; LIST=("${W[@]}"); fi
if [ -n "$MAKE" ]; then
  printf '%s\n' "${LIST[@]}" | xargs -P 3 -d '\n' -I{} bash -c '
    read -r n z s special secret mode <<<"$1"; [ -s "$WORLDGEN_DIR/$n/people.txt" ] && [ -s "$WORLDGEN_DIR/$n/world.wld" ] && exit 0
    [ "$special" = - ] || export WORLDGEN_SPECIAL="$special"; [ "$secret" = - ] || export WORLDGEN_SECRET="$secret"
    [ "$mode" = 0 ] || export WORLDGEN_MODE="$mode"
    WORLDGEN_ENDS=1 WORLDGEN_NUMBER="$s" "$2/tools/worldgen-dump.sh" "$n" "$s" "$z" || true' _ {} "$M"
fi
C="${WORLDGEN_CHECK:-$M/rust/target/release/worldgen_check}"
[ -n "${WORLDGEN_CHECK:-}" ] || (cd "$M/rust" && cargo build --release -q -p trs_worldgen 2>/dev/null) || { echo "the crate does not build" >&2; exit 2; }
printf '%s\n' "${LIST[@]}" | cut -d' ' -f1 | xargs -P 4 -I{} bash -c '
  [ -s "$1/people.txt" ] || { echo "$(basename "$1"): not made"; exit 1; }
  o="$("$2" "$1" --ends 2>&1)" && echo "$(basename "$1"): $(tail -1 <<<"$o")" || { echo "$(basename "$1"): NOT THE SAME"; grep -v "^same" <<<"$o" | cut -c1-240 | head -30; exit 1; }' _ "$WORLDGEN_DIR/{}" "$C"
