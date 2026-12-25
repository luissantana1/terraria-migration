#!/usr/bin/env bash
# Builds reference/recorder/*.cs against the original TerrariaServer.exe into reports/recorder/Recorder.exe.
set -euo pipefail
export DOTNET_ROOT="$HOME/.dotnet" PATH="$HOME/.dotnet:$PATH"
M="$(cd "$(dirname "$0")/.." && pwd)"; W="$(cd "$M/../terraria-reference/work" && pwd)"
OUT="$M/reports/recorder"; mkdir -p "$OUT"
R=(); for d in "$W"/*.dll "$W"/embedded/*.dll; do R+=("-r:$d"); done
dotnet "$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)" -nologo -nostdlib+ -unsafe+ -langversion:latest -optimize+ -target:exe -platform:x86 -nowarn:1701 \
  "${R[@]}" "-r:$W/TerrariaServer.exe" "-out:$OUT/Recorder.exe" "$M"/reference/recorder/*.cs
ls -la "$OUT/Recorder.exe"
