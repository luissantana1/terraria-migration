#!/usr/bin/env bash
# 10b-11: the native item services, ItemSpace, prefix rolls, crafting and reforge (terraria_rs item_fx, item/prefix.rs) against vanilla's C#,
# on the real classes in the capture host (csharp/common/PortDiag/ItemFxDiff.cs). Build first: tools/build-server.sh and
# cargo build --release -p terraria_rs -p trs_client.
# usage: tools/item-fx-diff.sh [rounds, default 60000] [first seed, default 1]
export NATIVE_HOST=0   # compares the native modules inside the C# server with vanilla
set -euo pipefail
MT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$MT/reports/item-fx-diff"; mkdir -p "$OUT"
ROUNDS=${1:-60000}; SEED=${2:-1}; JOBS=${ITEM_DIFF_JOBS:-3}
for ((j = 0; j < JOBS; j++)); do
  mkdir -p "$OUT/run$j"
  printf '0 arena\n30 key a down\n31 key a up\n60 itemdiff %s %s\n90 grab end\n' "$((ROUNDS / JOBS))" "$((SEED + j * 1000000))" > "$OUT/job$j.script"
  TRS_CAPTURE_SLOT="itemdiff$j" TRS_CAPTURE_PORT=$((27310 + j)) TRS_HOST_TIMEOUT_MS=400000 SCRIPT_OVERRIDE="$OUT/job$j.script" \
    timeout "${ITEM_DIFF_TIMEOUT:-280}" "$MT/tools/capture-port.sh" arena "$OUT/run$j" > "$OUT/capture$j.log" 2>&1 &
done
wait || true
STATUS=0
for ((j = 0; j < JOBS; j++)); do
  grep -aE '^\[ITEM-DIFF|^\[ITEM-FX|^  (native|vanilla) ' "$OUT/run$j/client.log" || true
  grep -qaE '^\[ITEM-DIFF\] DONE .* bad 0 ' "$OUT/run$j/client.log" || { echo "job $j: differences or no result, see $OUT/run$j/client.log"; STATUS=1; }
done
exit $STATUS
