#!/usr/bin/env bash
# Builds the plan 71 (9a0b, T2) FNA behaviour probe: csharp/spike/headless/FnaProbe.cs alone, against the game's FNA.dll and
# the reference libraries (the same references as the other probes; the host tree is not needed because the probe drives
# FNA's own event pump through Game.Tick() and pushes synthetic SDL3 events itself).
# Output: reports/fna-probe/FnaProbe.exe (gitignored). Written in 9a0b and NOT run: the run is the user's go.
#
# Run recipe (on the user's go, in a scratch folder, never in runtime/ and never with a real save):
#   mkdir -p <scratch> && cp reports/fna-probe/FnaProbe.exe <scratch>/
#   cp terraria-reference/runtime/FNA.dll terraria-reference/runtime/FNA.dll.config <scratch>/
#   cd <scratch> && SDL_VIDEO_DRIVER=dummy FNA_PROBE_LAYOUT=keycode  <the host the game uses> FnaProbe.exe
#   cd <scratch> && SDL_VIDEO_DRIVER=dummy FNA_PROBE_LAYOUT=scancode <the host the game uses> FnaProbe.exe
# The host: the one runtime/Terraria launches with (mono is not on PATH here). The output is the FNA_PROBE lines of
# csharp/spike/headless/FnaProbe.cs (section, label, source, measured, verdict); tools/fna-probe-check.py is not written yet.
set -euo pipefail

export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"

MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REF_ROOT="$(cd "$MIG_ROOT/../terraria-reference" && pwd)"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll 2>/dev/null | head -1)"
[ -n "$SDK_CSC" ] || { echo "csc.dll not found under ~/.dotnet/sdk" >&2; exit 2; }

WORK="$REF_ROOT/work"
PROBE="$MIG_ROOT/csharp/spike/headless/FnaProbe.cs"
OUT="$MIG_ROOT/reports/fna-probe"
[ -f "$PROBE" ] || { echo "missing probe source: $PROBE" >&2; exit 3; }
[ -f "$WORK/FNA.dll" ] || { echo "missing FNA.dll: $WORK/FNA.dll" >&2; exit 3; }
mkdir -p "$OUT"

RSP="$OUT/refs.rsp"
: > "$RSP"
echo "-nologo" >> "$RSP"
echo "-nostdlib+" >> "$RSP"
echo "-unsafe+" >> "$RSP"
echo "-langversion:latest" >> "$RSP"
echo "-target:exe" >> "$RSP"
echo "-debug:portable" >> "$RSP"
echo "-main:Terraria.PortDiag.FnaProbeProgram" >> "$RSP"
echo "-out:$OUT/FnaProbe.exe" >> "$RSP"

for d in "$WORK"/*.dll "$WORK"/embedded/*.dll; do
  echo "-r:$d" >> "$RSP"
done

echo "$PROBE" >> "$RSP"

set +e
dotnet "$SDK_CSC" @"$RSP" > "$OUT/build.log" 2>&1
STATUS=$?
set -e
ERRORS=$(grep -cE ': error ' "$OUT/build.log" || true)
WARNINGS=$(grep -cE ': warning ' "$OUT/build.log" || true)
echo "csc exit=$STATUS errors=$ERRORS warnings=$WARNINGS"
echo "log: $OUT/build.log"
exit $STATUS
