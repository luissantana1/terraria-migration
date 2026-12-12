#!/usr/bin/env bash
# Plan 70 8c1 part 7: the smart cursor comparison battery.
#   tools/smart-cursor-battery.sh <letter>
# Vanilla side: runs the server once with SMART_CURSOR_BATTERY (csharp/common/PortDiag/SmartCursorBattery.cs) over
# csharp/spike/headless/smart_cursor_fixtures.tsv -> reports/tmp-8/p7/v-<letter>.txt. Port side: the Rust test
# `smart_cursor_battery_equals_vanilla` runs the same fixture -> reports/tmp-8/p7/p-<letter>.txt and compares the two files
# line by line. Needs tools/build-server.sh first. Never overwrites an existing letter.
set -euo pipefail
L="${1:?letter}"
MIG="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$MIG/reports/tmp-8/p7"
mkdir -p "$OUT"
[ ! -e "$OUT/v-$L.txt" ] || { echo "letter $L already used" >&2; exit 2; }
SMART_CURSOR_BATTERY="$MIG/csharp/spike/headless/smart_cursor_fixtures.tsv" SMART_CURSOR_OUT="$OUT/v-$L.txt" \
  PLAYER_LIVE=1 SIM_LIVE=1 ORACLE_SLOT=1 ORACLE_WAIT_CAP=120 "$MIG/tools/run-oracle-server.sh" The_Dope_Base "$OUT/oracle-$L.txt" 10 > "$OUT/run-$L.txt" 2>&1 || true
[ -s "$OUT/v-$L.txt" ] || { echo "no vanilla output; see $OUT/run-$L.txt" >&2; exit 1; }
wc -l "$OUT/v-$L.txt"
