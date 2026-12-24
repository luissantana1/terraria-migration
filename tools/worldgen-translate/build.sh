#!/usr/bin/env bash
# Builds the translator (reports/worldgen-translate/translate.exe) when its source is newer. Called by run.sh and run-state.sh.
set -euo pipefail
export DOTNET_ROOT="$HOME/.dotnet" PATH="$HOME/.dotnet:$PATH"
M="$(cd "$(dirname "$0")/../.." && pwd)"; H="$M/tools/worldgen-translate"; O="$M/reports/worldgen-translate"; mkdir -p "$O"
if [ ! -e "$O/translate.exe" ] || [ "$H/Translate.cs" -nt "$O/translate.exe" ]; then
  cp "$M"/reports/rewriter-bin/Microsoft.CodeAnalysis*.dll "$O/"
  cp "$M/reports/rewriter-bin/rewriter.runtimeconfig.json" "$O/translate.runtimeconfig.json"
  { grep -v -e '^-out:' -e 'tools/rewriter/.*\.cs$' "$M/reports/rewriter-bin/build.rsp"; echo "-out:$O/translate.exe"; echo "-debug:embedded"; echo "$H/Translate.cs"; } > "$O/build.rsp"
  dotnet "$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)" @"$O/build.rsp" | { grep -v ': warning ' || true; }
fi
