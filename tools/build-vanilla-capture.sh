#!/usr/bin/env bash
# Builds the vanilla capture client (plan 72, "10a vanilla-capture compare"): a SCRATCH copy of pristine/ (raw decompile) with the
# rewriter's `input-raw` mode applied to the copy (vanilla's PlayerInput then reads a scripted keyboard and mouse), compiled with
# csharp/common/PortDiag/InputRaw.cs and csharp/spike/headless/VanillaCaptureProbe.cs as the entry point. server/ and host/ are not
# touched. Output: scratch-repro/vanilla-capture/build/Terraria.exe. Needs reports/rewriter-bin (tools/rewriter/build.sh).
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
echo "$MIG_ROOT/csharp/spike/headless/VanillaCaptureOracleStub.cs" >> "$RSP"   # the 3 oracle hooks pristine/ calls
echo "$MIG_ROOT/csharp/common/PortDiag/InputRaw.cs" >> "$RSP"
echo "$MIG_ROOT/csharp/common/PortDiag/CensusArena.cs" >> "$RSP"
echo "$MIG_ROOT/csharp/common/PortDiag/CensusEvents.cs" >> "$RSP"   # the census arena builder (plan 72 round 8)
echo "$MIG_ROOT/csharp/spike/headless/VanillaCaptureProbe.cs" >> "$RSP"
# input-raw on the COPY (the rewriter edits the files its rsp names; only $SRC files are rewritten, InputRaw.cs is not a target).
RW="$MIG_ROOT/reports/rewriter-bin"
[ -e "$RW/rewriter.exe" ] || bash "$MIG_ROOT/tools/rewriter/build.sh"
dotnet "$RW/rewriter.exe" --rsp "$RSP" --mode input-raw --apply
dotnet "$SDK_CSC" @"$RSP" > "$OUT/build.log" 2>&1 || true
echo "errors: $(grep -cE ': error ' "$OUT/build.log" || true)"
grep -E ': error ' "$OUT/build.log" | head -10
ls -la "$OUT/Terraria.exe"
