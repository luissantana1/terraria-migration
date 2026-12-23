#!/usr/bin/env bash
# Plan 72, 10b-12a: differential check of the native Player.TileInteractionsUse (terraria_rs tile_use) against the pristine C#, on the game's own Mono
# with the real FNA.dll. Builds tools/tile-use-diff/Harness.cs with the pristine method and the real TileUseBridge.cs. The a2 part of the chain (from
# `Main.tileSign` to the minecart track, managed until 10b-12a2) is replaced by one marker branch for its tiles.
# Usage: tools/tile-use-diff.sh [cases] [seed]. Needs `cargo build --release -p terraria_rs`; TILE_USE_LIB=<dir> takes the library from elsewhere.
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REF="$(cd "$MIG_ROOT/../terraria-reference" && pwd)"
export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"
OUT="$MIG_ROOT/reports/tile-use-diff"
RT="$OUT/rt"
LIB="${TILE_USE_LIB:-$MIG_ROOT/rust/target/release}"
mkdir -p "$OUT" "$RT"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)"
python3 - "$MIG_ROOT" "$OUT" <<'PY'
import sys
root, out = sys.argv[1], sys.argv[2]
h = open(root + '/tools/tile-use-diff/Harness.cs').read()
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
u = method('Player.cs', 'private void TileInteractionsUse(int myX, int myY)')
a = [i for i, l in enumerate(u) if l == '\t\t\telse if (Main.tileSign[Main.tile[myX, myY].type])']
b = [i for i, l in enumerate(u) if l.startswith('\t\t\tNewCraftingUI.RecipeFilter craftingFilterForTile')]
assert len(a) == 1 and len(b) == 1
u = u[:a[0]] + ['\t\t\telse if (Main.tile[myX, myY].type == 55 || Main.tile[myX, myY].type == 21 || Main.tile[myX, myY].type == 10 || Main.tile[myX, myY].type == 11 || Main.tile[myX, myY].type == 104) { flag2 = true; H.T("a2 " + Main.tile[myX, myY].type); }'] + u[b[0]:]
u = u[:2] + ['\t\tif (H.Native && Terraria.PortDiag.TileUseBridge.Live && Terraria.PortDiag.TileUseBridge.Use(this, myX, myY)) return;'] + u[2:]
u += method('Player.cs', 'private static bool IsHoveringOverABottomSideOfABed(int myX, int myY)')
for tag, m in (('#include_player', u), ('#include_including', method('Utils.cs', 'public static Rectangle Including(this Rectangle rect, Point point)')),
               ('#include_validate', method('WorldGen.cs', 'public static bool ValidateTileSquareIsActiveAndOfType(int topLeftX, int topLeftY, int width, int height, int type)'))):
    assert h.count(tag) == 1, tag
    h = h.replace(tag, '\n'.join(m))
open(out + '/Harness_full.cs', 'w').write(h)
PY
{
  echo "-nologo"; echo "-target:exe"; echo "-langversion:latest"; echo "-nullable-"; echo "-unsafe"; echo "-nostdlib+"
  echo "-nowarn:CS0219,CS0168,CS0649,CS0414,CS8321,CS0162,CS0169"
  echo "-out:$RT/Harness.exe"; echo "-main:Terraria.EntryPoint"
  for f in mscorlib System System.Core; do echo "-r:$REF/work/$f.dll"; done
  echo "-r:$REF/runtime/FNA.dll"
  echo "$OUT/Harness_full.cs"
  echo "$MIG_ROOT/csharp/common/PortDiag/TileUseBridge.cs"
} > "$OUT/build.rsp"
dotnet "$SDK_CSC" @"$OUT/build.rsp"
for f in monoconfig monomachineconfig mscorlib.dll System.dll System.Core.dll FNA.dll FNA.dll.config; do cp -r "$REF/runtime/$f" "$RT/"; done
cp "$REF/runtime/Terraria.bin.x86_64" "$RT/Harness.bin.x86_64"
ln -sfn "$REF/runtime/lib64" "$RT/lib64"
ln -sfn "$LIB/libterraria_rs.so" "$RT/libterraria_rs.so"
cd "$RT" && LD_LIBRARY_PATH="$RT:$LIB" ./Harness.bin.x86_64 "$@"
