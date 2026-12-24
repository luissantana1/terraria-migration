#!/usr/bin/env bash
# Build the headless migration host: TerrariaServer, which has no draw path at all.
# The client cannot be made bit-deterministic (see LOG.md Step C final); the server
# removes the whole class of nondeterminism rather than suppressing it.
# Mirrors the validated trial: Mono BCL + FNA + embedded libs as references,
# and the 100 embedded resources under their original logical names.
set -euo pipefail

export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"

MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# The Mono BCL, FNA and the extracted embedded libraries stay in the reference tree; this script
# only compiles a different source directory against them.
REF_ROOT="$(cd "$MIG_ROOT/../terraria-reference" && pwd)"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll 2>/dev/null | head -1)"
[ -n "$SDK_CSC" ] || { echo "csc.dll not found under ~/.dotnet/sdk" >&2; exit 2; }

SRC="$MIG_ROOT/server"
WORK="$REF_ROOT/work"
OUT="$MIG_ROOT/build-server"
REPORTS="$MIG_ROOT/reports"
mkdir -p "$OUT" "$REPORTS"

RSP="$OUT/refs.rsp"
: > "$RSP"
echo "-nologo" >> "$RSP"
echo "-nostdlib+" >> "$RSP"
echo "-unsafe+" >> "$RSP"
echo "-langversion:latest" >> "$RSP"
echo "-define:TRACE" >> "$RSP"
echo "-target:exe" >> "$RSP"
echo "-out:$OUT/TerrariaServer.exe" >> "$RSP"

# References: every Mono/game assembly in work/ plus the extracted embedded libraries.
for d in "$WORK"/*.dll "$WORK"/embedded/*.dll; do
  echo "-r:$d" >> "$RSP"
done

# Embedded resources: file and logical name come from the csproj, not guessed.
RES_COUNT=0
while IFS= read -r line; do
  file=$(sed -E 's/.*Include="([^"]+)".*/\1/' <<<"$line")
  name=$(sed -E 's/.*LogicalName="([^"]+)".*/\1/' <<<"$line")
  [ -f "$SRC/$file" ] || { echo "missing resource file: $file" >&2; exit 3; }
  echo "-resource:$SRC/$file,$name" >> "$RSP"
  RES_COUNT=$((RES_COUNT + 1))
done < <(grep 'EmbeddedResource Include' "$SRC/TerrariaServer.csproj")

# Sources.
find "$SRC" -name '*.cs' -not -path '*/obj/*' -not -path '*/bin/*' -not -name '*.orig' >> "$RSP"
# Our own C# lives OUTSIDE the decompiled tree, in csharp/, so it can be tracked by git: the
# decompile cannot be committed, but the oracle and the Rust bridge are our writing and must not
# be lost with it. They are compiled in from there rather than copied into $SRC.
find "$MIG_ROOT/csharp/server" -name '*.cs' >> "$RSP"
find "$MIG_ROOT/csharp/common" -name '*.cs' >> "$RSP"

echo "resources: $RES_COUNT"
set +e
dotnet "$SDK_CSC" @"$RSP" > "$REPORTS/rebuild-server.log" 2>&1
STATUS=$?
set -e
ERRORS=$(grep -cE ': error ' "$REPORTS/rebuild-server.log" || true)
WARNINGS=$(grep -cE ': warning ' "$REPORTS/rebuild-server.log" || true)
echo "csc exit=$STATUS errors=$ERRORS warnings=$WARNINGS"
echo "log: $REPORTS/rebuild-server.log"
# Plan 74, 15-9: the native world generator runs beside the game (csharp/common/PortDiag/WorldGenBridge.cs); without it the managed one is used.
G="$MIG_ROOT/rust/target/release/trs_worldgen"; [ ! -x "$G" ] || cp "$G" "$MIG_ROOT/runtime/"
exit $STATUS
