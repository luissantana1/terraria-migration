#!/usr/bin/env bash
# Plan 72, 10b-9f part 1: differential check of the native Projectile.Kill_ExplodeTiles, ExplodeTiles, ShouldWallExplode, CanExplodeTile and ExplodeCrackedTiles.
# Builds a console program from tools/proj-explode-diff/Harness.cs with the pristine method text pasted in (Projectile.cs Kill_ExplodeTiles 79014-79396,
# ShouldWallExplode 80377, CanExplodeTile 80401, ExplodeTiles 80473, ExplodeCrackedTiles 80524) and the rewriter's hooks, plus the real
# csharp/common/PortDiag/ProjExplodeBridge.cs; runs the managed and the native bodies (libterraria_rs.so, `cargo build --release -p terraria_rs`) on
# random small worlds and projectiles and compares every draw, world write and the final world. Prints MISMATCH lines and "DONE cases N ... mismatches M".
# Output goes to reports/proj-explode-diff/ (gitignored).
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"
OUT="$MIG_ROOT/reports/proj-explode-diff"
mkdir -p "$OUT"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)"
FW="$(ls -d /usr/share/dotnet/shared/Microsoft.NETCore.App/*/ | head -1)"
FWVER="$(ls "$HOME"/.dotnet/shared/Microsoft.NETCore.App | tail -1)"
python3 - "$MIG_ROOT" "$OUT" <<'PY'
import sys
root, out = sys.argv[1], sys.argv[2]
h = open(root + '/tools/proj-explode-diff/Harness.cs').read()
p = open(root + '/pristine/Terraria/Projectile.cs', encoding='utf-8-sig').read().split('\n')
def find(head):
    idx = [i for i, l in enumerate(p) if l.strip() == head]
    assert len(idx) == 1, head
    return idx[0] + 1
def span(start):
    i, d, seen = start - 1, 0, False
    while True:
        d += p[i].count('{') - p[i].count('}')
        seen = seen or '{' in p[i]
        if seen and d == 0:
            return p[start - 1:i + 1]
        i += 1
B = 'Terraria.PortDiag.ProjExplodeBridge'
def hook(body, stmt):
    assert body[1].strip() == '{'
    return [body[0], body[1], '\t\tif (H.Native && ' + B + '.Live && ' + stmt + ';'] + body[2:]
k = span(find('private void Kill_ExplodeTiles()'))
k[0] = k[0].replace('private void', 'public void')
k = hook(k, B + '.KillExplodeTiles(this)) return')
sw = hook(span(find('public bool ShouldWallExplode(Vector2 compareSpot, int radius, int minI, int maxI, int minJ, int maxJ)')), B + '.TryShouldWallExplode(this, compareSpot, radius, minI, maxI, minJ, maxJ, out bool __w)) return __w')
ce = hook(span(find('public bool CanExplodeTile(int x, int y, bool explodeHardmodeOres = false)')), B + '.TryCanExplodeTile(this, x, y, explodeHardmodeOres, out bool __c)) return __c')
et = hook(span(find('public void ExplodeTiles(Vector2 compareSpot, int radius, int minI, int maxI, int minJ, int maxJ, bool wallSplode, bool explodeHardmodeOres = false)')), B + '.ExplodeTiles(this, compareSpot, radius, minI, maxI, minJ, maxJ, wallSplode, explodeHardmodeOres)) return')
ec = hook(span(find('public void ExplodeCrackedTiles(Vector2 compareSpot, int radius, int minI, int maxI, int minJ, int maxJ)')), B + '.ExplodeCrackedTiles(this, compareSpot, radius, minI, maxI, minJ, maxJ)) return')
h = h.replace('#include_methods', '\n'.join(k + sw + ce + et + ec))
open(out + '/Harness_full.cs', 'w').write(h)
PY
{
  echo "-nologo"; echo "-target:exe"; echo "-langversion:latest"; echo "-nullable-"; echo "-unsafe"
  echo "-nowarn:CS0219,CS0168,CS0649,CS0414,CS8321,CS0162,CS0169"
  echo "-out:$OUT/harness.exe"; echo "-main:Terraria.EntryPoint"
  for f in "$FW"*.dll; do echo "-r:$f"; done
  echo "$OUT/Harness_full.cs"
  echo "$MIG_ROOT/csharp/common/PortDiag/ProjExplodeBridge.cs"
} > "$OUT/build.rsp"
dotnet "$SDK_CSC" @"$OUT/build.rsp"
cat > "$OUT/harness.runtimeconfig.json" <<JSON
{ "runtimeOptions": { "tfm": "net10.0", "framework": { "name": "Microsoft.NETCore.App", "version": "$FWVER" } } }
JSON
export LD_LIBRARY_PATH="$MIG_ROOT/rust/target/release"
dotnet "$OUT/harness.exe"
