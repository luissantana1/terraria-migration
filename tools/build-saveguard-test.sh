#!/usr/bin/env bash
# Builds the managed check of the host's write guard (plan 72, 10a.12 close-out 2a): csharp/common/PortDiag/SaveGuard.cs plus
# csharp/spike/headless/SaveGuardTest.cs, alone (no game tree). Output: reports/saveguard-test/SaveGuardTest.exe (gitignored).
# Run it with the game's Mono host on a scratch folder: `<mono host> SaveGuardTest.exe <scratch dir>` (it writes only a temp
# folder under that argument and deletes it).
set -euo pipefail

export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"

MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REF_ROOT="$(cd "$MIG_ROOT/../terraria-reference" && pwd)"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll 2>/dev/null | head -1)"
[ -n "$SDK_CSC" ] || { echo "csc.dll not found under ~/.dotnet/sdk" >&2; exit 2; }

WORK="$REF_ROOT/work"
OUT="$MIG_ROOT/reports/saveguard-test"
mkdir -p "$OUT"

RSP="$OUT/refs.rsp"
: > "$RSP"
echo "-nologo" >> "$RSP"
echo "-nostdlib+" >> "$RSP"
echo "-unsafe+" >> "$RSP"
echo "-langversion:latest" >> "$RSP"
echo "-target:exe" >> "$RSP"
echo "-main:SaveGuardTestProgram" >> "$RSP"
echo "-out:$OUT/SaveGuardTest.exe" >> "$RSP"
for d in "$WORK"/*.dll; do echo "-r:$d" >> "$RSP"; done
echo "$MIG_ROOT/csharp/common/PortDiag/SaveGuard.cs" >> "$RSP"
echo "$MIG_ROOT/csharp/spike/headless/SaveGuardTest.cs" >> "$RSP"

set +e
dotnet "$SDK_CSC" @"$RSP" > "$OUT/build.log" 2>&1
STATUS=$?
set -e
ERRORS=$(grep -cE ': error ' "$OUT/build.log" || true)
echo "csc exit=$STATUS errors=$ERRORS"
echo "log: $OUT/build.log"
exit $STATUS
