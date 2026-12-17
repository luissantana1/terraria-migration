#!/usr/bin/env bash
# Builds the plan 71 probe pass E1 text probe (TextProbe.cs, main TextProbeProgram; UiLinkProbe.cs for its page helpers): the host sources plus csharp/spike/headless/DrawRecordProbe.cs (for DrawProbeGame)
# and csharp/spike/headless/UiLinkProbe.cs (the entry point, csc -main). A Terraria.exe for a scratch run folder only.
# Output: $OUT/Terraria.exe (default reports/text-probe, gitignored; set OUT to a scratch folder) (gitignored). Same references and resources as tools/build-host.sh.
set -euo pipefail

export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"

MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REF_ROOT="$(cd "$MIG_ROOT/../terraria-reference" && pwd)"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll 2>/dev/null | head -1)"
[ -n "$SDK_CSC" ] || { echo "csc.dll not found under ~/.dotnet/sdk" >&2; exit 2; }

SRC="$MIG_ROOT/host"
WORK="$REF_ROOT/work"
OUT="${OUT:-$MIG_ROOT/reports/text-probe}"
mkdir -p "$OUT"

RSP="$OUT/refs.rsp"
: > "$RSP"
echo "-nologo" >> "$RSP"
echo "-nostdlib+" >> "$RSP"
echo "-unsafe+" >> "$RSP"
echo "-langversion:latest" >> "$RSP"
echo "-define:TRACE" >> "$RSP"
echo "-target:exe" >> "$RSP"
echo "-debug:portable" >> "$RSP"
echo "-main:Terraria.PortDiag.TextProbeProgram" >> "$RSP"
echo "-out:$OUT/Terraria.exe" >> "$RSP"

for d in "$WORK"/*.dll "$WORK"/embedded/*.dll; do
  echo "-r:$d" >> "$RSP"
done

RES_COUNT=0
while IFS= read -r line; do
  file=$(sed -E 's/.*Include="([^"]+)".*/\1/' <<<"$line")
  name=$(sed -E 's/.*LogicalName="([^"]+)".*/\1/' <<<"$line")
  [ -f "$SRC/$file" ] || { echo "missing resource file: $file" >&2; exit 3; }
  echo "-resource:$SRC/$file,$name" >> "$RSP"
  RES_COUNT=$((RES_COUNT + 1))
done < <(grep 'EmbeddedResource Include' "$SRC/Terraria.csproj")

find "$SRC" -name '*.cs' -not -path '*/obj/*' -not -path '*/bin/*' -not -name '*.orig' >> "$RSP"
find "$MIG_ROOT/csharp/client" -name '*.cs' >> "$RSP"
find "$MIG_ROOT/csharp/common" -name '*.cs' >> "$RSP"
echo "$MIG_ROOT/csharp/spike/headless/DrawRecordProbe.cs" >> "$RSP"
echo "$MIG_ROOT/csharp/spike/headless/UiLayoutProbe.cs" >> "$RSP"  # DrawRecordProbe.cs calls UiLayoutProbeProgram
echo "$MIG_ROOT/csharp/spike/headless/UiLinkProbe.cs" >> "$RSP"
echo "$MIG_ROOT/csharp/spike/headless/TextProbe.cs" >> "$RSP"

echo "resources: $RES_COUNT"
set +e
dotnet "$SDK_CSC" @"$RSP" > "$OUT/build.log" 2>&1
STATUS=$?
set -e
ERRORS=$(grep -cE ': error ' "$OUT/build.log" || true)
WARNINGS=$(grep -cE ': warning ' "$OUT/build.log" || true)
echo "csc exit=$STATUS errors=$ERRORS warnings=$WARNINGS"
echo "log: $OUT/build.log"
exit $STATUS
