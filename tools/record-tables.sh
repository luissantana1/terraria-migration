#!/usr/bin/env bash
# Writes tables from the original server program into the folder given, about 10 s:  record-tables.sh DIR [tables|lang]
#   tables (default)   maplegend.tsv, bestiary.tsv (reference/recorder/Tables.cs)     lang   vanilla's texts and names (LangTables.cs)
set -euo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"; mkdir -p "$1"; D="$(realpath "$1")"; RT="$M/runtime-slots/state-tables-$$"; mkdir -p "$D/save"
. "$M/tools/recorder-slot.sh"; trap 'rm -rf "$RT" "$D/save"' EXIT
recorder_slot "$RT"; cd "$RT"
env -u DISPLAY -u WAYLAND_DISPLAY MONO_IOMAP=all STATE_DUMP="$D" STATE_DUMP_TICKS="${2:-tables}" CLIENT_EXE="$M/../terraria-reference/work/Terraria.exe" LANG_BATTERY="$M/reference/fixtures/lang_battery.tsv" STATE_DUMP_RULES="$M/tools/worldgen-translate/state.txt" \
  timeout 100 ./Recorder.bin.x86_64 -savedirectory "$D/save" < /dev/null > "$D/tables.log" 2>&1 || { tail -5 "$D/tables.log" >&2; exit 1; }
