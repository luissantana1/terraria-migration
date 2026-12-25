#!/usr/bin/env bash
# 10b-10b: the native spawn code (ABI 31, npc/update/u9..u14 and spawn_kit) against vanilla's C#, on a real world in the capture host
# (csharp/common/PortDiag/SpawnDiff.cs). Build first: tools/build-server.sh, cargo build --release -p terraria_rs -p trs_client.
# usage: tools/spawn-diff.sh [rounds, default 60000] [first seed, default 1]
# SPAWN_DIFF_MUTATE=1: a scratch build of the server where every numeric literal of vanilla's spawn text can be changed; after the
# comparison each literal is changed in turn and some case must then differ (SURVIVED lines name the line and literal no case noticed).
export NATIVE_HOST=0   # compares the native modules inside the C# server with vanilla
set -euo pipefail
MT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$MT/reports/spawn-diff"; mkdir -p "$OUT"
ROUNDS=${1:-60000}; SEED=${2:-1}
JOBS=${SPAWN_DIFF_JOBS:-3}
EXE="$MT/build-server/TerrariaServer.exe"
if [ "${SPAWN_DIFF_MUTATE:-0}" = 1 ]; then
  export DOTNET_ROOT="$HOME/.dotnet"; export PATH="$HOME/.dotnet:$PATH"
  CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)"
  EXE="$OUT/TerrariaServer.exe"
  : > "$OUT/skip"
  for try in 1 2 3 4 5 6; do
    python3 - "$MT" "$OUT" <<'PY'
import re, sys
mt, out = sys.argv[1:]
src = mt + '/server/Terraria/NPC.cs'
L = open(src, encoding='utf-8-sig').read().split('\n')
skip = set(int(x) for x in open(out + '/skip').read().split())
def at(text, start=0): return next(i for i in range(start, len(L)) if text in L[i])
regions = [(at('public Spawner()'), at('public static void SpawnFaelings')), (at('SpawnWOFCSharp(Vector2'), at('public static void UpdateProtectedSpawnSlots'))]
ids = []
for a, b in regions:
    for n in range(a, b):
        t = L[n].strip()
        if n in skip or re.match(r'(case |public |private |internal |const |\[)', t) or 'short' in t: continue
        def lit(m, n=n):
            v = m[0]; ids.append((n + 1, v)); k = len(ids) - 1
            return 'global::Terraria.PortDiag.SpawnMut.%s(%d, %s)' % ('F' if v.endswith('f') else 'D' if '.' in v else 'I', k, v)
        L[n] = re.sub(r'(?<![\w.])\d+(?:\.\d+)?f?\b', lit, L[n])
open(out + '/NPC.cs', 'w').write('\n'.join(L))
open(out + '/mutants.txt', 'w').write(''.join('%d %s\n' % x for x in ids))
rsp = open(mt + '/build-server/refs.rsp').read().replace(src, out + '/NPC.cs').replace('-out:' + mt + '/build-server/TerrariaServer.exe', '-out:' + out + '/TerrariaServer.exe')
open(out + '/refs.rsp', 'w').write(rsp)
PY
    if dotnet "$CSC" @"$OUT/refs.rsp" > "$OUT/build.log" 2>&1; then break; fi
    grep ': error ' "$OUT/build.log" | grep -oE 'NPC\.cs\([0-9]+' | grep -oE '[0-9]+$' | awk '{print $1-1}' | sort -u >> "$OUT/skip"
    [ "$try" = 6 ] && { grep ': error ' "$OUT/build.log" | head; exit 1; }
  done
  export SPAWN_DIFF_MUTANTS=$(wc -l < "$OUT/mutants.txt")
  echo "mutants: $SPAWN_DIFF_MUTANTS, skipped lines: $(wc -l < "$OUT/skip")"
fi
for ((j = 0; j < JOBS; j++)); do
  mkdir -p "$OUT/run$j"
  printf '0 arena\n30 key a down\n31 key a up\n60 spawndiff %s %s\n90 grab end\n' "$((ROUNDS / JOBS))" "$((SEED + j * 1000000))" > "$OUT/job$j.script"
  TRS_CAPTURE_SLOT="spawndiff$j" TRS_CAPTURE_PORT=$((27300 + j)) TRS_HOST_TIMEOUT_MS=400000 TRS_SERVER_EXE="$EXE" SCRIPT_OVERRIDE="$OUT/job$j.script" \
    timeout "${SPAWN_DIFF_TIMEOUT:-280}" "$MT/tools/capture-port.sh" arena "$OUT/run$j" > "$OUT/capture$j.log" 2>&1 &
done
wait || true
STATUS=0
for ((j = 0; j < JOBS; j++)); do
  grep -aE '^\[SPAWN-DIFF|^  (native|vanilla) ' "$OUT/run$j/client.log" || true
  grep -qaE '^\[SPAWN-DIFF\] DONE .* bad 0 ' "$OUT/run$j/client.log" || { echo "job $j: differences or no result, see $OUT/run$j/client.log"; STATUS=1; }
done
if [ "${SPAWN_DIFF_MUTATE:-0}" = 1 ]; then
  python3 - "$MT" "$OUT" "$JOBS" <<'PY'
import re, sys
mt, out, jobs = sys.argv[1], sys.argv[2], int(sys.argv[3])
src = open(mt + '/server/Terraria/NPC.cs', encoding='utf-8-sig').read().split('\n')
mut = [l.split() for l in open(out + '/mutants.txt')]
runs = []
for j in range(jobs):
    d = {}
    for l in open('%s/run%d/client.log' % (out, j), errors='replace'):
        m = re.match(r'\[SPAWN-MUT\] (?:SURVIVED (\d+) cases (\d+)|UNREACHED (\d+))', l)
        if m: d[int(m[1] or m[3])] = int(m[2] or 0)
    runs.append(d)
left = {i: sum(d[i] for d in runs) for i in range(len(mut)) if all(i in d for d in runs)}
for i, n in left.items(): print('SURVIVED line %s literal %s cases %d | %s' % (mut[i][0], mut[i][1], n, src[int(mut[i][0]) - 1].strip()[:150]))
print('MUTANTS %d killed %d survived %d unreached %d' % (len(mut), len(mut) - len(left), sum(n > 0 for n in left.values()), sum(n == 0 for n in left.values())))
PY
fi
exit $STATUS
