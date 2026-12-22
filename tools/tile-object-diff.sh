#!/usr/bin/env bash
# Plan 72, 10b-9d: differential check of the native TileObject.CanPlace, TileObject.Place and WorldGen.IsTileReplaceable against the pristine C# methods.
# Builds a console program from pristine/Terraria/TileObject.cs 29-858 and WorldGen.cs 62945-62993 (the method texts), the real TileObjectPreviewData,
# AnchorData, PlacementHook, Point16 and the enums, a procedural TileObjectData stub (width, height, origin, alternates with directions, four anchors with
# every AnchorType flag, wall anchors, random and specific random styles, placement hooks, style wrapping), stubs for Tile, Main and the helpers (generated from the
# pristine signatures as in tile-place-diff.sh), plus the real csharp/common/PortDiag/TileObjectBridge.cs, TilePlaceBridge.cs and TilePlaceHelpers.cs, and runs
# vanilla and the native path (libterraria_rs.so) over every tile type, styles, directions, onlyCheck, forcedRandom, six neighbour maps, borders, net modes and
# five random streams. It compares the returned bool, the TileObject out data, the three preview structures, the hook, kill, slope and net calls in order, the tile
# writes in the neighbourhood and every draw. Prints MISMATCH lines and "DONE cases N mismatches M". Output goes to reports/tile-object-diff/ (gitignored).
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"
OUT="$MIG_ROOT/reports/tile-object-diff"
mkdir -p "$OUT"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)"
FW="$(ls -d /usr/share/dotnet/shared/Microsoft.NETCore.App/*/ | head -1)"
FWVER="$(ls "$HOME"/.dotnet/shared/Microsoft.NETCore.App | tail -1)"
python3 - "$MIG_ROOT" "$OUT" <<'PY'
import re, sys
root, out = sys.argv[1], sys.argv[2]
h = open(root + '/tools/tile-object-diff/Head.cs').read() + open(root + '/tools/tile-object-diff/Prog.cs').read()
src = open(root + '/pristine/Terraria/WorldGen.cs').read()
lines = src.split('\n')
method = ''
repl = '\n'.join(lines[62944:62993]) + '\n'
assert 'IsTileReplaceable' in lines[62944]
to = open(root + '/pristine/Terraria/TileObject.cs').read().split('\n')
end = [k for k, l in enumerate(to) if 'public static void DrawPreview' in l][0]
tobj = '\n'.join(to[28:end]) + '\n'
assert 'public static bool Place(TileObject' in to[28]
names = [n for n in ['SquareTileFrame','SquareWallFrame','SolidTile','IsTreeType','Place2xX','Place2x2','Place3x3Wall','Place3x2','CheckAndAdjustMultiDirectionalTile','PlaceJunglePlant','PlaceDoor','PlaceCatTail','Place2x2Style','Place2x2Horizontal','Place1x2','TopEdgeCanBeAttachedTo','PlantSeaOat','PlaceXmasTree','PlaceWoman','PlaceUnderwaterPlant','PlaceTight','PlaceSunflower','PlaceSign','PlacePot','PlaceOnTable1x1','PlaceObject','PlaceMB','PlaceMan','PlaceLogicTiles','PlaceLilyPad','PlaceGnome','PlaceDye','PlaceChest','PlaceChand','PlaceCannon','PlaceBanner','PlaceBamboo','PlaceAlch','Place6x4Wall','Place6x3','Place5x4','Place4x3Wall','Place4x2','Place3x4','Place3x3','Place3x2Wall','Place3x1','Place2x3Wall','Place2x1','Place1xX','Place1x2Top','Place1x1','IsFitToPlaceFlowerIn','InWorld','HasValidGroundForGlowTulipBelowSpot','HasValidGroundForAbigailsFlowerBelowSpot','GrowCatTail','GetRainbowPaintIDForPosition'] if n != 'InWorld']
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
open(out + '/Harness_full.cs', 'w').write(h.replace('#include_method', method).replace('#include_helpers', '\n'.join(stubs)).replace('#include_replaceable', repl).replace('#include_tileobject', tobj))
PY
{
  echo "-nologo"; echo "-target:exe"; echo "-langversion:latest"; echo "-nullable-"; echo "-unsafe"
  echo "-nowarn:CS0219,CS0168,CS0649,CS0414,CS8321,CS0162,CS0169,CS0108,CS0114,CS0660,CS0661"
  echo "-out:$OUT/harness.exe"
  for f in "$FW"*.dll; do echo "-r:$f"; done
  echo "$OUT/Harness_full.cs"
  echo "$MIG_ROOT/csharp/common/PortDiag/TilePlaceBridge.cs"
  echo "$MIG_ROOT/csharp/common/PortDiag/TileObjectBridge.cs"
  for f in DataStructures/TileObjectPreviewData.cs DataStructures/AnchorData.cs DataStructures/PlacementHook.cs DataStructures/Point16.cs Enums/AnchorType.cs Enums/TileObjectDirection.cs; do echo "$MIG_ROOT/pristine/Terraria/$f"; done
  echo "$MIG_ROOT/csharp/common/PortDiag/TilePlaceHelpers.cs"
} > "$OUT/build.rsp"
dotnet "$SDK_CSC" @"$OUT/build.rsp"
cat > "$OUT/harness.runtimeconfig.json" <<JSON
{ "runtimeOptions": { "tfm": "net10.0", "framework": { "name": "Microsoft.NETCore.App", "version": "$FWVER" } } }
JSON
export LD_LIBRARY_PATH="$MIG_ROOT/rust/target/release"
dotnet "$OUT/harness.exe"
