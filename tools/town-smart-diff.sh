#!/usr/bin/env bash
# Plan 72, 10b-12c and 10b-5: differential check of the native town room manager and smart interact lookup (terraria_rs town_rooms, smart_interact) against
# the pristine C#, on the game's own Mono with the real FNA.dll. Usage: tools/town-smart-diff.sh [cases] [seed]. Needs `cargo build --release -p terraria_rs`;
# TOWN_SMART_LIB=<dir> takes the library from elsewhere.
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REF="$(cd "$MIG_ROOT/../terraria-reference" && pwd)"
export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"
OUT="$MIG_ROOT/reports/town-smart-diff"
RT="$OUT/rt"
LIB="${TOWN_SMART_LIB:-$MIG_ROOT/rust/target/release}"
mkdir -p "$OUT" "$RT"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)"
python3 - "$MIG_ROOT" "$OUT" <<'PY'
import re, sys
root, out = sys.argv[1], sys.argv[2]
h = open(root + '/tools/town-smart-diff/Harness.cs').read()
def lines(name): return open(root + '/pristine/Terraria/' + name, encoding='utf-8-sig').read().split('\n')
def paste(name, *heads):
    L, res = lines(name), []
    for head in heads:
        idx = [i for i, l in enumerate(L) if l.strip().startswith(head)]
        assert len(idx) == 1, (head, len(idx))
        i, d, seen = idx[0], 0, False
        while True:
            d += L[i].count('{') - L[i].count('}')
            seen = seen or '{' in L[i]
            res.append(L[i]); i += 1
            if seen and d == 0: break
    return '\n'.join(res)
prov = '\n'.join(lines('GameContent/ObjectInteractions/TileSmartInteractCandidateProvider.cs'))
kinds = sorted({int(k) for k in re.findall(r'case (\d+):', prov)} | {172, 215, 4, 26, 13})
def wrap(cls, base):
    return ('\t\tpublic class %s : dynamic_ { %s m = new %s(); public override bool HasRoom(int t, out Point p) { return m.HasRoom(t, out p); } public override bool HasRoomQuick(int t) { return m.HasRoomQuick(t); } '
      'public override void SetRoom(int t, int x, int y) { m.SetRoom(t, x, y); } public override void SetRoom(int t, Point p) { m.SetRoom(t, p); } public override void KickOut(NPC n) { m.KickOut(n); } '
      'public override void KickOut(int t) { m.KickOut(t); } public override void AddOccupantsToList(int x, int y, List<int> l) { m.AddOccupantsToList(x, y, l); } public override byte GetHouseholdStatus(NPC n) { return m.GetHouseholdStatus(n); } '
      'public override void DisplayRooms() { m.DisplayRooms(); } public override void Clear() { m.Clear(); } public override void Load(BinaryReader r) { m.Load(r); } public override void Save(BinaryWriter w) { m.Save(w); } '
      'public override bool CanNPCsLiveWithEachOther(NPC a, NPC b) { return m.CanNPCsLiveWithEachOther(a, b); } }') % (cls, base, base)
parts = {
 'worldgen': paste('WorldGen.cs', 'public static bool InWorld(int x, int y, int fluff = 0)'),
 'collision': paste('Collision.cs', 'public static bool InTileBounds(int x, int y, int lx, int ly, int hx, int hy)'),
 'utils': paste('Utils.cs', 'public static float Distance(this Rectangle r, Vector2 point)', 'public static Vector2 ClosestPointInRect(this Rectangle r, Vector2 point)', 'public static Point ToTileCoordinates(this Vector2 vec)',
    'public static Point ToPoint(this Vector2 v)', 'public static float Distance(this Vector2 Origin, Vector2 Target)', 'public static Rectangle CenteredRectangle(Vector2 center, Vector2 size)', 'public static T Clamp<T>(T value, T min, T max)',
    'public static bool FloatIntersect(', 'public static Vector2 TopLeft(this Rectangle r)', 'public static Vector2 TopRight(this Rectangle r)', 'public static Vector2 BottomLeft(this Rectangle r)', 'public static Vector2 BottomRight(this Rectangle r)'),
 'player': paste('Player.cs', 'public bool IsWithinSnappngRangeToTile(', 'public void SmartInteractLookup()', 'private void SmartInteractLookup_PrepareCommonlyUsedInfo(', 'public bool HasItem(int type)', 'public List<int> GetListOfProjectilesToInteractWithHack()'),
 'main': paste('Main.cs', 'public static void ClearSmartInteract()', 'public static Vector2 ReverseGravitySupport(Vector2 pos, float height = 0f)'),
 'kinds': ', '.join(map(str, kinds)),
 'wrappers': wrap('Old', 'TownRoomManager') + '\n' + wrap('New', 'TownRoomManagerHooked'),
}
for tag, m in parts.items():
    assert h.count('#include_' + tag + '\n') == 1, tag
    h = h.replace('#include_' + tag + '\n', m + '\n')
open(out + '/Harness_full.cs', 'w').write(h)
hooked = open(root + '/server/Terraria/GameContent/TownRoomManager.cs', encoding='utf-8-sig').read()
assert hooked.count('TownRoomsBridge.Live') == 12, hooked.count('TownRoomsBridge.Live')
open(out + '/Hooked.cs', 'w').write(hooked.replace('class TownRoomManager', 'class TownRoomManagerHooked'))
PY
P="$MIG_ROOT/pristine/Terraria"
{
  echo "-nologo"; echo "-target:exe"; echo "-langversion:latest"; echo "-nullable-"; echo "-unsafe"; echo "-nostdlib+"
  echo "-nowarn:CS0219,CS0168,CS0649,CS0414,CS8321,CS0162,CS0169"
  echo "-out:$RT/Harness.exe"; echo "-main:Terraria.EntryPoint"
  for f in mscorlib System System.Core; do echo "-r:$REF/work/$f.dll"; done
  echo "-r:$REF/runtime/FNA.dll"
  echo "$OUT/Harness_full.cs"; echo "$OUT/Hooked.cs"; echo "$P/GameContent/TownRoomManager.cs"; echo "$P/DataStructures/TileReachCheckSettings.cs"
  for f in SmartInteractSystem SmartInteractScanSettings ISmartInteractBlockReasonProvider ISmartInteractCandidate ISmartInteractCandidateProvider BlockBecauseYouAreOverAnImportantTile \
    NPCSmartInteractCandidateProvider ProjectileSmartInteractCandidateProvider PotionOfReturnSmartInteractCandidateProvider TileSmartInteractCandidateProvider PotionOfReturnHelper; do echo "$P/GameContent/ObjectInteractions/$f.cs"; done
  echo "$MIG_ROOT/csharp/common/PortDiag/TownRoomsBridge.cs"; echo "$MIG_ROOT/csharp/common/PortDiag/SmartInteractBridge.cs"
} > "$OUT/build.rsp"
dotnet "$SDK_CSC" @"$OUT/build.rsp"
for f in monoconfig monomachineconfig mscorlib.dll System.dll System.Core.dll FNA.dll FNA.dll.config; do cp -r "$REF/runtime/$f" "$RT/"; done
cp "$REF/runtime/Terraria.bin.x86_64" "$RT/Harness.bin.x86_64"
ln -sfn "$REF/runtime/lib64" "$RT/lib64"
ln -sfn "$LIB/libterraria_rs.so" "$RT/libterraria_rs.so"
cd "$RT" && LD_LIBRARY_PATH="$RT:$LIB" ./Harness.bin.x86_64 "$@"
