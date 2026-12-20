#!/usr/bin/env bash
# Generates tools/capture/arena.script (plans/72 round 8, sub-step a) from the census itself: the oracle server runs PLAYER_CENSUS=1 with
# PLAYER_CENSUS_DUMP set, and PlayerCensus writes the controls (key transitions), teleports, equipment, buffs and the kill of the movement,
# liquid and death phases in script ticks. usage: tools/gen-census-script.sh [out]  (default tools/capture/arena.script)
set -eu
MT=/home/luis/games/Terraria-port-decomp/terraria-migration
OUT=${1:-$MT/tools/capture/arena.script}
TMP=$(mktemp "$MT/scratch-repro/arena-dump.XXXXXX")
cd "$MT"
PLAYER_CENSUS=1 PLAYER_CENSUS_DUMP="$TMP" ORACLE_SLOT=3 ORACLE_WAIT_CAP=900 timeout ${GEN_TIMEOUT:-3000} tools/run-oracle-server.sh Kingdom_of_Hoodlums scratch-repro/arena-oracle.txt ${GEN_TICKS:-12000} >/dev/null 2>&1 || true
[ -s "$TMP" ] || { echo "no dump written"; exit 1; }
# Keys first at a tick: sort by tick, keep the file order inside a tick.
python3 - "$TMP" "$OUT" <<'PY'
import sys
lines=[l.rstrip('\n') for l in open(sys.argv[1])]
head=[l for l in lines if l.startswith('#')]
body=[(int(l.split()[0]),i,l) for i,l in enumerate(lines) if l and not l.startswith('#') and l.split()[0].isdigit()]
body.sort(key=lambda t:(t[0],t[1]))
open(sys.argv[2],'w').write('\n'.join(head+[b[2] for b in body])+'\n')
PY
rm -f "$TMP"
echo "wrote $OUT ($(wc -l < "$OUT") lines)"
