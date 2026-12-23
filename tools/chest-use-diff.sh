#!/usr/bin/env bash
# Plan 72, 10b-12b: differential check of the native chest writers, Travelling Merchant arrival and track switches (terraria_rs chest_use) against the pristine C#, on the game's own Mono
# with the real FNA.dll. Builds tools/chest-use-diff/Harness.cs with the pristine methods and the real ChestUseBridge.cs.
# Usage: tools/chest-use-diff.sh [cases] [seed] [entry]. Needs `cargo build --release -p terraria_rs`; CHEST_USE_LIB=<dir> takes the library from elsewhere.
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REF="$(cd "$MIG_ROOT/../terraria-reference" && pwd)"
export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"
OUT="$MIG_ROOT/reports/chest-use-diff"
RT="$OUT/rt"
LIB="${CHEST_USE_LIB:-$MIG_ROOT/rust/target/release}"
mkdir -p "$OUT" "$RT"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)"
python3 - "$MIG_ROOT" "$OUT" <<'PY'
import re, sys
root, out = sys.argv[1], sys.argv[2]
h = open(root + '/tools/chest-use-diff/Harness.cs').read()
def method(name, head):
    L = open(root + '/pristine/Terraria/' + name, encoding='utf-8-sig').read().split('\n')
    idx = [i for i, l in enumerate(L) if l.strip() == head]
    assert len(idx) == 1, head
    i, d, seen = idx[0], 0, False
    while True:
        d += L[i].count('{') - L[i].count('}')
        seen = seen or '{' in L[i]
        if seen and d == 0:
            return L[idx[0]:i + 1]
        i += 1
def head(f, h_):
    if not h_.endswith('('): return h_
    c = [l.strip() for l in open(root + '/pristine/Terraria/' + f, encoding='utf-8-sig') if h_ in l and l.startswith('\t') and l[1] != '\t' and 'static' in l]
    assert len(c) == 1, (h_, c)
    return c[0]
# The hooks as the rewriter writes them, live only on the native side.
hooks = {}
R = open(root + '/tools/rewriter/Rewriter.cs').read()
R = R[R.index('ChestUseHooks = {'):]
for m in re.finditer(r'\("/Terraria/([^"]+)", "([^"]+?)\\n\\t\{\\n", "if \(([^"]+?)\\n"\)', R[:R.index('};')]):
    hooks[m[1], m[2]] = 'if (H.Native && ' + m[3]
assert len(hooks) == 20, len(hooks)
used = set()
def paste(f, *heads):
    out = []
    for h_ in heads:
        full = [k for k in hooks if k[0] == f and (k[1] == h_ or (h_.endswith('(') and h_ in k[1]))]
        m = method(f, full[0][1] if full else head(f, h_))
        if full:
            m = m[:2] + [hooks[full[0]]] + m[2:]
            used.add(full[0])
        out += m
    return '\n'.join(out)
parts = {
 'extract': paste('GameContent/ExtractinatorHelper.cs', ' RollExtractinatorDrop(', ' RollOreEarlymode(', ' RollOreHardmode('),
 'dd2': paste('GameContent/Events/DD2Event.cs', ' ClearAllDD2EnergyCrystalsInChests('),
 'utils': paste('Utils.cs', 'public static long CoinsCount(out bool overFlowing, Item[] inv, params int[] ignoreSlots)', 'public static int[] CoinsSplit(long count)', 'public static Rectangle CenteredRectangle(Vector2 center, Vector2 size)'),
 'projectile': paste('Projectile.cs', ' UseGasTrapInChest('),
 'minecart': paste('Minecart.cs', ' HitTrackSwitch(', ' FlipSwitchTrack(', 'public static Vector2 GetMagnetPosition(Vector2 Position, int Width, int Height, Customization settings)',
    'private static short FrontTrack(this Tile tileTrack)', 'private static void FrontTrack(this Tile tileTrack, short trackID)', 'private static short BackTrack(this Tile tileTrack)', 'private static void BackTrack(this Tile tileTrack, short trackID)'),
 'wiring': paste('Wiring.cs', ' Extractinator(', ' Hopper(', 'private static bool TryFindChestForExtractinator(int lookupX, int lookupY, out int chestIndex)', 'private static bool TryToPutItemInChest(WorldItem worldItem, Chest chest)',
    'private static bool TryMoveCoinsInChest(WorldItem worldItem, Chest chest)', 'private static bool TryAddingToEmptySlot(WorldItem worldItem, ref Item chestItem)', 'private static bool TryAddingToStack(WorldItem worldItem, ref Item chestItem)'),
 'worldgen': paste('WorldGen.cs', ' SpawnTravelNPC(', ' Place3x2(', ' PlaceChest(', ' PlaceChestDirect('),
 'chest': paste('Chest.cs', ' Unlock(', ' Lock(', ' FindEmptyChest(', ' NearOtherChests(', ' AfterPlacement_Hook(', ' CreateChest(', ' CanDestroyChest(', ' DestroyChest(', ' DestroyChestDirect(',
    'public static Chest CreateWorldChest(int index, int x, int y)', 'public static void Assign(Chest chest)', 'public static void RemoveChest(int chestIndex)', 'public static int UsingChest(int i)', 'public static int FindChest(int X, int Y)',
    'public static bool IsLocked(int x, int y)', 'public static bool IsLocked(Tile t)', 'public static List<int> GetCurrentlyOpenChests()'),
}
assert len(used) == 20, set(hooks) - used
for tag, m in parts.items():
    assert h.count('#include_' + tag + '\n') == 1, tag
    h = h.replace('#include_' + tag + '\n', m + '\n')
open(out + '/Harness_full.cs', 'w').write(h)
PY
{
  echo "-nologo"; echo "-target:exe"; echo "-langversion:latest"; echo "-nullable-"; echo "-unsafe"; echo "-nostdlib+"
  echo "-nowarn:CS0219,CS0168,CS0649,CS0414,CS8321,CS0162,CS0169"
  echo "-out:$RT/Harness.exe"; echo "-main:Terraria.EntryPoint"
  for f in mscorlib System System.Core; do echo "-r:$REF/work/$f.dll"; done
  echo "-r:$REF/runtime/FNA.dll"
  echo "$OUT/Harness_full.cs"
  echo "$MIG_ROOT/csharp/common/PortDiag/ChestUseBridge.cs"
} > "$OUT/build.rsp"
dotnet "$SDK_CSC" @"$OUT/build.rsp"
for f in monoconfig monomachineconfig mscorlib.dll System.dll System.Core.dll FNA.dll FNA.dll.config; do cp -r "$REF/runtime/$f" "$RT/"; done
cp "$REF/runtime/Terraria.bin.x86_64" "$RT/Harness.bin.x86_64"
ln -sfn "$REF/runtime/lib64" "$RT/lib64"
ln -sfn "$LIB/libterraria_rs.so" "$RT/libterraria_rs.so"
cd "$RT" && LD_LIBRARY_PATH="$RT:$LIB" ./Harness.bin.x86_64 "$@"
