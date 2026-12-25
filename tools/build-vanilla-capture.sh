#!/usr/bin/env bash
# Builds the vanilla capture client (plan 72, "10a vanilla-capture compare"): a SCRATCH copy of pristine/ (raw decompile) with the
# input reads routed to a script by reference/capture/RouteInput.cs (vanilla's PlayerInput then reads a scripted keyboard and mouse), compiled with
# reference/capture/InputRaw.cs and VanillaCaptureProbe.cs (the entry point). Output: scratch-repro/vanilla-capture/build/Terraria.exe.
set -euo pipefail
export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REF_ROOT="$(cd "$MIG_ROOT/../terraria-reference" && pwd)"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll 2>/dev/null | head -1)"
[ -n "$SDK_CSC" ] || { echo "csc.dll not found" >&2; exit 2; }
WORK="$REF_ROOT/work"
BASE="$MIG_ROOT/scratch-repro/vanilla-capture"
SRC="$BASE/src"; OUT="$BASE/build"
mkdir -p "$OUT"
rsync -a --delete --exclude obj --exclude bin "$MIG_ROOT/pristine/" "$SRC/"
# No Steam on this run: the social layer starts in mode None (the stock client needs a running Steam for the achievement key).
sed -i 's/SocialAPI\.Initialize();/SocialAPI.Initialize(Terraria.Social.SocialMode.None);/' "$SRC/Terraria/Program.cs"
grep -q "SocialMode.None" "$SRC/Terraria/Program.cs" || { echo "social patch failed" >&2; exit 3; }
RSP="$OUT/refs.rsp"
: > "$RSP"
for o in -nologo -nostdlib+ -unsafe+ -langversion:latest "-define:TRACE;VANILLA_CAPTURE" -target:exe "-main:Terraria.PortDiag.VanillaCaptureProgram" "-out:$OUT/Terraria.exe"; do echo "$o" >> "$RSP"; done
for d in "$WORK"/*.dll "$WORK"/embedded/*.dll; do echo "-r:$d" >> "$RSP"; done
while IFS= read -r line; do
  file=$(sed -E 's/.*Include="([^"]+)".*/\1/' <<<"$line")
  name=$(sed -E 's/.*LogicalName="([^"]+)".*/\1/' <<<"$line")
  echo "-resource:$SRC/$file,$name" >> "$RSP"
done < <(grep 'EmbeddedResource Include' "$SRC/Terraria.csproj")
find "$SRC" -name '*.cs' -not -path '*/obj/*' -not -path '*/bin/*' >> "$RSP"
echo "$MIG_ROOT/reference/capture/VanillaCaptureOracleStub.cs" >> "$RSP"   # the 3 oracle hooks pristine/ calls
echo "$MIG_ROOT/reference/capture/InputRaw.cs" >> "$RSP"
echo "$MIG_ROOT/reference/capture/CensusArena.cs" >> "$RSP"
echo "$MIG_ROOT/reference/capture/CensusEvents.cs" >> "$RSP"   # the census arena builder (plan 72 round 8)
echo "$MIG_ROOT/reference/capture/VanillaCaptureProbe.cs" >> "$RSP"
# The input reads of the COPY.
"$MIG_ROOT/tools/roslyn/build.sh" "$MIG_ROOT/reports/route-input/route-input.exe" "$MIG_ROOT/reference/capture/RouteInput.cs"
dotnet "$MIG_ROOT/reports/route-input/route-input.exe" "$RSP"
dotnet "$SDK_CSC" @"$RSP" > "$OUT/build.log" 2>&1 || true
echo "errors: $(grep -cE ': error ' "$OUT/build.log" || true)"
grep -E ': error ' "$OUT/build.log" | head -10
ls -la "$OUT/Terraria.exe"
