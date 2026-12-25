#!/usr/bin/env bash
# Plan 74, 15-0: generates one world with the original TerrariaServer.exe and dumps the generator's state after every pass (reference/worldgen/WorldGenDump.cs).
#   tools/worldgen-dump.sh NAME [SEED] [SIZE 1-3]
# Output: $WORLDGEN_DIR/NAME/ (default ~/.cache/trs-worldgen): state_NNN.bin, passes.txt, seed.txt, manifest.txt, log.txt.
# WORLDGEN_CALLS=FILE (generated/calls.txt): makes the world, then calls each method of that list many times and dumps the state around each (Probe.cs).
# WORLDGEN_CLEARED=1: only writes cleared.bin (the state before `Reset`) next to the files that are there.
# WORLDGEN_SECRET=dualDungeons,...: secret seeds that are on, by the name of their field in WorldGen.SecretSeed (kept in secret.txt).
# WORLDGEN_PEOPLE=1: writes no states, only the lists and people.txt (who lives in the new world).
# WORLDGEN_SPECIAL=skyblock,remix,...: special seeds that are on, by their name in the server's settings file.
# WORLDGEN_MODE=0-3: classic (as without it), expert, master, journey.
# WORLDGEN_ENDS=1: writes only the state before the first pass and the finished world (worldgen_check --ends).
# WORLDGEN_NUMBER=N: the seed as a number; the text of a special seed draws another one each time.
# Real saves are never touched: own HOME and save folder.
set -euo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"
N="${1:?name}"; SEED="${2:-1234567}"; SIZE="${3:-1}"
[[ "$N" =~ ^[A-Za-z0-9_-]+$ ]] || { echo "bad name" >&2; exit 2; }
[ -e "$M/reports/worldgen-dump/WorldGenDump.exe" ] || "$M/tools/build-worldgen-dump.sh"
D="${WORLDGEN_DIR:-$HOME/.cache/trs-worldgen}/$N"; mkdir -p "$D"
[ -n "${WORLDGEN_CLEARED:-}" ] || find "$D" -maxdepth 1 -type f \( -name 'state_*' -o -name 'cleared.bin' -o -name '*.txt' \) -delete
T="$(mktemp -d "$HOME/.cache/worldgen-run.XXXXXX")"; P=
trap '[ -z "$P" ] || kill "$P" 2>/dev/null || true; rm -rf "${T:?}"' EXIT
mkdir -p "$T/rt" "$T/home" "$T/save"
rsync -a --exclude '*.exe*' --exclude libterraria_rs.so --exclude client-crashlog.txt "$M/runtime/" "$T/rt/"
cp "$M/../terraria-reference/work/TerrariaServer.exe" "$M/reports/worldgen-dump/WorldGenDump.exe" "$T/rt/"
cp "$T/rt/TerrariaServer.bin.x86_64" "$T/rt/WorldGenDump.bin.x86_64"
S=$SECONDS; cd "$T/rt"
env -u DISPLAY -u WAYLAND_DISPLAY HOME="$T/home" XDG_DATA_HOME="$T/home/data" WORLDGEN_DUMP="$D" ${WORLDGEN_CALLS:+WORLDGEN_CALLS="$WORLDGEN_CALLS"} MONO_IOMAP=all timeout "${WORLDGEN_TIMEOUT:-900}" \
  ./WorldGenDump.bin.x86_64 -savedirectory "$T/save" -world "$T/save/w.wld" -autocreate "$SIZE" -worldname "$N" -seed "$SEED" -noupnp -players 1 < /dev/null > "$T/log.txt" 2>&1 &
P=$!; R=0; wait "$P" || R=$?; P=
[ -n "${WORLDGEN_CLEARED:-}" ] && [ "$R" = 0 ] && { ls -la "$D/cleared.bin"; exit 0; }
cp "$T/log.txt" "$D/log.txt"
[ "$R" = 0 ] && [ -s "$D/manifest.txt" ] || { echo "generation failed (exit $R); log: $D/log.txt" >&2; tail -c 1500 "$D/log.txt" >&2; exit 1; }
echo "$N: $((SECONDS - S)) s, $(find "$D" -name 'state_*' | wc -l) states, $(du -sh "$D" | cut -f1), $(tail -1 "$D/manifest.txt")$([ -e "$D/exceptions.txt" ] && echo ", exceptions in: $(cut -f1 "$D/exceptions.txt" | tr '\n' ' ')")"
