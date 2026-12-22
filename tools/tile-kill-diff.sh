#!/usr/bin/env bash
# Plan 72, 10b-9h1: differential check of the native WorldGen.KillTile against the pristine C# method. Built on 10b-9c's harness: the same generated
# helper stubs (so TilePlaceBridge.cs and TilePlaceHelpers.cs compile; KillTile shares 9c's host operations), plus pristine KillTile (64160-64565) and
# stubs for its own callees (tile entities, items, projectiles, sends, the private helpers the bridge reaches by reflection), plus the real
# csharp/common/PortDiag/TileKillBridge.cs. Random neighbourhoods around every interesting tile type, world flags, net modes, fail/effectOnly/noItem,
# border positions and five random streams; compares the helper calls in order, the tile state around, the projectiles and every draw.
# Builds a console program from pristine/Terraria/WorldGen.cs 59953-60906 and 67079-67227 (the method texts), stubs for Tile, Main, the sound engine, the
# content sets and every managed helper they call (the helper stubs are generated from the pristine signatures; they log their arguments, draw like
# the real ones where it matters and touch the tile), plus the real csharp/common/PortDiag/TilePlaceBridge.cs and the generated TilePlaceHelpers.cs, and
# runs vanilla and the native path (libterraria_rs.so) over every tile type with styles, neighbour maps, mute/forced/plr, world flags, border positions and
# five random streams. It compares the return value, the helper and sound calls in order, the tile writes in the neighbourhood and every draw.
# Prints MISMATCH lines and "DONE cases N mismatches M". Output goes to reports/tile-place-diff/ (gitignored).
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"
OUT="$MIG_ROOT/reports/tile-kill-diff"
mkdir -p "$OUT"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)"
FW="$(ls -d /usr/share/dotnet/shared/Microsoft.NETCore.App/*/ | head -1)"
FWVER="$(ls "$HOME"/.dotnet/shared/Microsoft.NETCore.App | tail -1)"
python3 - "$MIG_ROOT" "$OUT" <<'PY'
import re, sys
root, out = sys.argv[1], sys.argv[2]
h = open(root + '/tools/tile-kill-diff/Harness.cs').read()
src = open(root + '/pristine/Terraria/WorldGen.cs').read()
lines = src.split('\n')
kt = '\n'.join(lines[64159:64565]) + '\n'
assert 'public static void KillTile(int i, int j, bool fail = false' in lines[64159]
method = '\n'.join(lines[59952:60906]) + '\n' + '\n'.join(lines[67078:67227]) + '\n'
assert 'public static bool PlaceTile(' in lines[59952] and 'KillTile_PlaySounds' in lines[67078]
names = ['SquareTileFrame','SquareWallFrame','SolidTile','IsTreeType','Place2xX','Place2x2','Place3x3Wall','Place3x2','CheckAndAdjustMultiDirectionalTile','PlaceJunglePlant','PlaceDoor','PlaceCatTail','Place2x2Style','Place2x2Horizontal','Place1x2','TopEdgeCanBeAttachedTo','PlantSeaOat','PlaceXmasTree','PlaceWoman','PlaceUnderwaterPlant','PlaceTight','PlaceSunflower','PlaceSign','PlacePot','PlaceOnTable1x1','PlaceObject','PlaceMB','PlaceMan','PlaceLogicTiles','PlaceLilyPad','PlaceGnome','PlaceDye','PlaceChest','PlaceChand','PlaceCannon','PlaceBanner','PlaceBamboo','PlaceAlch','Place6x4Wall','Place6x3','Place5x4','Place4x3Wall','Place4x2','Place3x4','Place3x3','Place3x2Wall','Place3x1','Place2x3Wall','Place2x1','Place1xX','Place1x2Top','Place1x1','IsFitToPlaceFlowerIn','InWorld','HasValidGroundForGlowTulipBelowSpot','HasValidGroundForAbigailsFlowerBelowSpot','GrowCatTail','GetRainbowPaintIDForPosition']
pure = {'SolidTile','IsTreeType','TopEdgeCanBeAttachedTo','IsFitToPlaceFlowerIn','InWorld','HasValidGroundForGlowTulipBelowSpot','HasValidGroundForAbigailsFlowerBelowSpot','GetRainbowPaintIDForPosition'}
stubs = []
for n in names:
    m = None
    for mm in re.finditer(r'^\t(public|private) static (\w+) ' + n + r'\(([^)]*)\)', src, re.M):
        if n == 'SolidTile' and not mm.group(3).startswith('int i'): continue
        if n == 'InWorld' and not mm.group(3).startswith('int x'): continue
        m = mm; break
    assert m, n
    vis, ret, params = m.group(1), m.group(2), m.group(3)
    plist = [p.strip() for p in params.split(',') if p.strip()]
    pn = []
    outs = []
    for p in plist:
        p2 = p.split('=')[0].strip()
        nm = p2.split()[-1]
        if p2.startswith('out '): outs.append(nm)
        else: pn.append(nm)
    ints = [x for x in pn if re.search(r'\bint\s+' + x + r'\b', params)]
    a0 = ints[0] if len(ints) > 0 else '0'; a1 = ints[1] if len(ints) > 1 else '0'
    logexpr = '"' + n + '(" + ' + ' + "," + '.join('(object)' + x for x in pn) + ' + ")"' if pn else '"' + n + '()"'
    body = ''
    if n not in pure: body += 'Program.Log(%s); ' % logexpr
    if n.startswith('Place') and n not in ('PlaceCatTail',): body += 'Program.Touch(%s, %s, %d); ' % (a0, a1, len(n))
    for o in outs: body = '%s = 0; ' % o + body
    if n == 'PlaceCatTail': body += 'int r = Main.rand.Next(3); return r == 0 ? new Point(-1, -1) : new Point(%s, %s); ' % (a0, a1)
    elif ret == 'void': pass
    elif ret == 'bool': body += 'return ((%s * 3 + %s * 5 + %d) & 1) == 0; ' % (a0, a1, len(n))
    elif ret == 'int': body += 'return %s & 7; ' % a0
    elif ret == 'byte': body += 'return (byte)((%s + %s) %% 31); ' % (a0, a1)
    else: raise Exception(ret + n)
    stubs.append('\t%s static %s %s(%s) { %s}' % (vis, ret, n, params, body))
def span(L, head):
    idx = [i for i, l in enumerate(L) if l.strip() == head]
    assert len(idx) == 1, head
    i, d, seen = idx[0], 0, False
    while True:
        d += L[i].count('{') - L[i].count('}')
        seen = seen or '{' in L[i]
        if seen and d == 0:
            return L[idx[0]:i + 1]
        i += 1
ck = []
for head in ('public static bool CanKillTile(int i, int j, SpecialKillTileContext context)', 'public static bool CanKillTile(int i, int j)', 'public static bool CanKillTile(int i, int j, out bool blockDamaged)'):
    ck += span(lines, head)
for n in ('PlaceWire', 'PlaceWire2', 'PlaceWire3', 'PlaceWire4', 'PlaceActuator', 'KillWire', 'KillWire2', 'KillWire3', 'KillWire4', 'KillActuator'):
    ck += span(lines, 'public static bool %s(int i, int j)' % n)
wl = open(root + '/pristine/Terraria/Wiring.cs', encoding='utf-8-sig').read().split('\n')
ac = span(wl, 'public static bool Actuate(int i, int j)')
open(out + '/Harness_full.cs', 'w').write(h.replace('#include_method', method).replace('#include_helpers', '\n'.join(stubs)).replace('#include_killtile', kt).replace('#include_cankill', '\n'.join(ck)).replace('#include_actuate', '\n'.join(ac)))
PY
{
  echo "-nologo"; echo "-target:exe"; echo "-langversion:latest"; echo "-nullable-"; echo "-unsafe"
  echo "-nowarn:CS0219,CS0168,CS0649,CS0414,CS8321,CS0162,CS0169,CS0108,CS0114"
  echo "-out:$OUT/harness.exe"
  for f in "$FW"*.dll; do echo "-r:$f"; done
  echo "$OUT/Harness_full.cs"
  echo "$MIG_ROOT/csharp/common/PortDiag/TilePlaceBridge.cs"
  echo "$MIG_ROOT/csharp/common/PortDiag/TilePlaceHelpers.cs"
  echo "$MIG_ROOT/csharp/common/PortDiag/TileKillBridge.cs"
} > "$OUT/build.rsp"
dotnet "$SDK_CSC" @"$OUT/build.rsp"
cat > "$OUT/harness.runtimeconfig.json" <<JSON
{ "runtimeOptions": { "tfm": "net10.0", "framework": { "name": "Microsoft.NETCore.App", "version": "$FWVER" } } }
JSON
export LD_LIBRARY_PATH="$MIG_ROOT/rust/target/release"
dotnet "$OUT/harness.exe"
