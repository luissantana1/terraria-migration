#!/usr/bin/env bash
# Plan 72, 10b-9g1: differential check of the native NPC.NewNPC, NPC.ReleaseNPC, WorldGen.PlaceLiquid and Liquid.AddWater (the body behind the liquid
# admission gate) against the pristine C#, on the game's own Mono runtime. Builds tools/spawn-liquid-diff/Harness.cs with the pristine text pasted
# in (NewNPC, GetAvailableNPCSlot, IsSpawnSlotInUse, GiveTownUniqueDataToNPCsThatNeedIt, ReleaseNPC; PlaceLiquid, InWorld, GetLiquidChangeType;
# GetLiquidMergeTypes, AddWater with the trees' reference-record call) and the rewriter's hooks, plus the real NpcNewBridge.cs and
# LiquidPlaceBridge.cs, against terraria-reference/work's Mono BCL; runs it with a copy of the game's Mono loader in reports/spawn-liquid-diff/rt.
# Needs `cargo build --release -p terraria_rs`. Prints MISMATCH lines and "DONE cases N mismatches M". Output: reports/spawn-liquid-diff/.
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REF="$(cd "$MIG_ROOT/../terraria-reference" && pwd)"
export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"
OUT="$MIG_ROOT/reports/spawn-liquid-diff"
RT="$OUT/rt"
mkdir -p "$OUT" "$RT"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)"
python3 - "$MIG_ROOT" "$OUT" <<'PY'
import sys
root, out = sys.argv[1], sys.argv[2]
h = open(root + '/tools/spawn-liquid-diff/Harness.cs').read()
def lines(name):
    return open(root + '/pristine/Terraria/' + name, encoding='utf-8-sig').read().split('\n')
def method(src, head):
    idx = [i for i, l in enumerate(src) if l.strip() == head]
    assert len(idx) == 1, head
    i, d, seen = idx[0], 0, False
    while True:
        d += src[i].count('{') - src[i].count('}')
        seen = seen or '{' in src[i]
        if seen and d == 0:
            return src[idx[0]:i + 1]
        i += 1
def hook(body, stmt):
    assert body[1].strip() == '{'
    return [body[0], body[1], '\t\tif (H.Native && ' + stmt + ';'] + body[2:]
NB, LB = 'Terraria.PortDiag.NpcNewBridge', 'Terraria.PortDiag.LiquidPlaceBridge'
N, W, L = lines('NPC.cs'), lines('WorldGen.cs'), lines('Liquid.cs')
npc = hook(method(N, 'public static int NewNPC(IEntitySource source, int X, int Y, int Type, int Start = 0, float ai0 = 0f, float ai1 = 0f, float ai2 = 0f, float ai3 = 0f, int Target = 255)'),
           NB + '.Live && ' + NB + '.TryNewNPC(source, X, Y, Type, Start, ai0, ai1, ai2, ai3, Target, out int __r)) return __r')
npc += method(N, 'private static int GetAvailableNPCSlot(int Type, int startIndex)') + method(N, 'private static bool IsSpawnSlotInUse(int slot)')
npc += method(N, 'private static void GiveTownUniqueDataToNPCsThatNeedIt(int Type, int nextNPC)')
npc += hook(method(N, 'public static int ReleaseNPC(int x, int y, int Type, int Style, int who)'), NB + '.Live && ' + NB + '.TryReleaseNPC(x, y, Type, Style, who, out int __r)) return __r')
wg = hook(method(W, 'public static bool PlaceLiquid(int x, int y, byte liquidType, byte amount)'), LB + '.Live && ' + LB + '.TryPlaceLiquid(x, y, liquidType, amount, out bool __r)) return __r')
wg += method(W, 'public static bool InWorld(int x, int y, int fluff = 0)') + method(W, 'public static TileChangeType GetLiquidChangeType(int liquidType, int otherLiquidType)')
aw = hook(method(L, 'public static void AddWater(int x, int y)'), LB + '.Live && ' + LB + '.TryAddWater(x, y)) return')
k = [i for i, l in enumerate(aw) if 'if (numLiquid >= curMaxLiquid - 1)' in l]
assert len(k) == 1
aw.insert(k[0], '\t\tglobal::Terraria.PortDiag.LiquidBridge.RecordReferenceAddWater(x, y);')
lq = aw + method(L, 'public static void GetLiquidMergeTypes(int thisLiquidType, out int liquidMergeTileType, out int liquidMergeType, bool waterNearby, bool lavaNearby, bool honeyNearby, bool shimmerNearby)')
for tag, b in (('#include_npc', npc), ('#include_worldgen', wg), ('#include_liquid', lq)):
    assert h.count(tag) == 1, tag
    h = h.replace(tag, '\n'.join(b))
open(out + '/Harness_full.cs', 'w').write(h)
PY
{
  echo "-nologo"; echo "-target:exe"; echo "-langversion:latest"; echo "-nullable-"; echo "-unsafe"; echo "-nostdlib+"
  echo "-nowarn:CS0219,CS0168,CS0649,CS0414,CS8321,CS0162,CS0169"
  echo "-out:$RT/Harness.exe"; echo "-main:Terraria.EntryPoint"
  for f in mscorlib System System.Core; do echo "-r:$REF/work/$f.dll"; done
  echo "-r:$REF/runtime/FNA.dll"
  echo "$OUT/Harness_full.cs"
  echo "$MIG_ROOT/csharp/common/PortDiag/NpcNewBridge.cs"; echo "$MIG_ROOT/csharp/common/PortDiag/LiquidPlaceBridge.cs"
} > "$OUT/build.rsp"
dotnet "$SDK_CSC" @"$OUT/build.rsp"
# The game's Mono loader runs <its own name>.exe from its directory: a copy named Harness.bin.x86_64 runs Harness.exe.
for f in monoconfig monomachineconfig mscorlib.dll System.dll System.Core.dll FNA.dll FNA.dll.config; do cp -r "$REF/runtime/$f" "$RT/"; done
cp "$REF/runtime/Terraria.bin.x86_64" "$RT/Harness.bin.x86_64"
ln -sfn "$REF/runtime/lib64" "$RT/lib64"
ln -sfn "$MIG_ROOT/rust/target/release/libterraria_rs.so" "$RT/libterraria_rs.so"
cd "$RT" && LD_LIBRARY_PATH="$RT:$MIG_ROOT/rust/target/release" ./Harness.bin.x86_64
