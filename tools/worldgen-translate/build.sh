#!/usr/bin/env bash
# Builds the translator (reports/worldgen-translate/translate.exe) when its source is newer. Called by run.sh and run-state.sh.
set -euo pipefail
M="$(cd "$(dirname "$0")/../.." && pwd)"
"$M/tools/roslyn/build.sh" "$M/reports/worldgen-translate/translate.exe" "$M/tools/worldgen-translate/Translate.cs"
