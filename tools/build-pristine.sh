#!/usr/bin/env bash
# Build the PRISTINE decompile -- raw ILSpy output, no instrumentation of any kind.
# Its only purpose is the Step B A/B: prove the instrumented host behaves like stock
# before any measurement is taken against the host.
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

SRC="$MIG_ROOT/pristine"
WORK="$REF_ROOT/work"
OUT="$MIG_ROOT/build-pristine"
REPORTS="$MIG_ROOT/reports"
mkdir -p "$OUT" "$REPORTS"

RSP="$OUT/refs.rsp"
: > "$RSP"
echo "-nologo" >> "$RSP"
echo "-nostdlib+" >> "$RSP"
echo "-unsafe+" >> "$RSP"
echo "-langversion:latest" >> "$RSP"
echo "-define:TRACE" >> "$RSP"
echo "-target:winexe" >> "$RSP"
echo "-win32icon:$SRC/app.ico" >> "$RSP"
echo "-win32manifest:$SRC/app.manifest" >> "$RSP"
echo "-out:$OUT/Terraria.exe" >> "$RSP"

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
done < <(grep 'EmbeddedResource Include' "$SRC/Terraria.csproj")

# Sources.
# In the order of the first computer's list: the translator (tools/worldgen-translate) writes some branches in this order.
while IFS= read -r f; do [ -f "$SRC/$f" ] || { echo "missing source: $f" >&2; exit 3; }; echo "$SRC/$f" >> "$RSP"; done < <(sed -n 's#^[0-9a-f]*  \./\(.*\.cs\)$#\1#p' "$MIG_ROOT/reference/original/pristine.sha256")
# The three hooks the tree calls (Main.DoUpdate), as no-ops.
echo "$MIG_ROOT/reference/capture/VanillaCaptureOracleStub.cs" >> "$RSP"

echo "resources: $RES_COUNT"
set +e
dotnet "$SDK_CSC" @"$RSP" > "$REPORTS/rebuild-pristine.log" 2>&1
STATUS=$?
set -e
ERRORS=$(grep -cE ': error ' "$REPORTS/rebuild-pristine.log" || true)
WARNINGS=$(grep -cE ': warning ' "$REPORTS/rebuild-pristine.log" || true)
echo "csc exit=$STATUS errors=$ERRORS warnings=$WARNINGS"
echo "log: $REPORTS/rebuild-pristine.log"
exit $STATUS
