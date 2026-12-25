#!/usr/bin/env bash
# Plan 74, 15-0: builds reference/worldgen/*.cs against the original TerrariaServer.exe into reports/worldgen-dump/ (run by tools/worldgen-dump.sh).
set -euo pipefail
export DOTNET_ROOT="$HOME/.dotnet" PATH="$HOME/.dotnet:$PATH"
M="$(cd "$(dirname "$0")/.." && pwd)"; W="$(cd "$M/../terraria-reference/work" && pwd)"
OUT="$M/reports/worldgen-dump"; mkdir -p "$OUT"
R=(); for d in "$W"/*.dll "$W"/embedded/*.dll; do R+=("-r:$d"); done
dotnet "$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)" -nologo -nostdlib+ -langversion:latest -optimize+ -target:exe -platform:x86 -nowarn:1701 \
  "${R[@]}" "-r:$W/TerrariaServer.exe" "-out:$OUT/WorldGenDump.exe" "$M/reference/worldgen/WorldGenDump.cs" "$M/reference/worldgen/Probe.cs"
ls -la "$OUT/WorldGenDump.exe"
