#!/usr/bin/env bash
# Cross-check of tools/gen-input-tables.py (plan 71, sub-step 9a2): reads the installed FNA.dll by reflection and compares
# the Keys, Buttons and ButtonState names and values with the table generated from FNA's source. Written in 9a2 and NOT
# run: it needs the Mono host the game uses (mono is not on PATH on this machine), so the run is the user's go.
# Output: reports/input-tables/InputTablesProbe.exe and reports/input-tables/dll-dump.txt (gitignored under /reports/).
#
# Run recipe (on the user's go):
#   tools/gen-input-tables.sh            builds the probe, copies FNA.dll and its config to a scratch folder, runs the probe
#                                        under $MONO (default: mono), then runs tools/gen-input-tables.py --dll-dump
set -euo pipefail

export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"

MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REF_ROOT="$(cd "$MIG_ROOT/../terraria-reference" && pwd)"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll 2>/dev/null | head -1)"
[ -n "$SDK_CSC" ] || { echo "csc.dll not found under ~/.dotnet/sdk" >&2; exit 2; }

WORK="$REF_ROOT/work"
PROBE="$MIG_ROOT/csharp/spike/headless/InputTablesProbe.cs"
OUT="$MIG_ROOT/reports/input-tables"
MONO_HOST="${MONO:-mono}"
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
echo "-main:Terraria.PortDiag.InputTablesProbeProgram" >> "$RSP"
echo "-out:$OUT/InputTablesProbe.exe" >> "$RSP"
for d in "$WORK"/*.dll "$WORK"/embedded/*.dll; do
  echo "-r:$d" >> "$RSP"
done
echo "$PROBE" >> "$RSP"

set +e
dotnet "$SDK_CSC" @"$RSP" > "$OUT/build.log" 2>&1
STATUS=$?
set -e
echo "csc exit=$STATUS errors=$(grep -cE ': error ' "$OUT/build.log" || true)"
[ "$STATUS" -eq 0 ] || { echo "build failed: $OUT/build.log" >&2; exit "$STATUS"; }

SCRATCH="$(mktemp -d "$OUT/run.XXXXXX")"
cp "$REF_ROOT/runtime/FNA.dll" "$REF_ROOT/runtime/FNA.dll.config" "$OUT/InputTablesProbe.exe" "$SCRATCH/"
(cd "$SCRATCH" && "$MONO_HOST" InputTablesProbe.exe "$SCRATCH/FNA.dll") > "$OUT/dll-dump.txt"
rm -rf "$SCRATCH"

python3 "$MIG_ROOT/tools/gen-input-tables.py" --dll-dump "$OUT/dll-dump.txt"
