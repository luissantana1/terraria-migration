#!/usr/bin/env bash
# Builds the translator (reports/worldgen-translate/translate.exe) when its source is newer. Called by run.sh and run-state.sh.
set -euo pipefail
M="$(cd "$(dirname "$0")/../.." && pwd)"
T="$M/tools/worldgen-translate"; E="$M/reports/worldgen-translate/translate.exe"
for f in NetSource ModSource; do [ ! "$T/$f.cs" -nt "$E" ] || rm -f "$E"; done
"$M/tools/roslyn/build.sh" "$M/reports/worldgen-translate/translate.exe" "$T/Translate.cs" "$T/NetSource.cs" "$T/ModSource.cs"
