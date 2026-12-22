#!/usr/bin/env bash
# Plan 72, 10b-9h2c: differential check of the native HitTile (the tile-damage buffer) against the pristine C#, on the game's own Mono runtime with
# the real FNA.dll. Builds tools/hit-tile-diff/Harness.cs with pristine HitTile.cs pasted in (DrawFreshAnimations dropped; the rewriter's hooks guarded
# by H.Native) and the real HitTileBridge.cs; runs it with a copy of the game's Mono loader in reports/hit-tile-diff/rt. Needs
# `cargo build --release -p terraria_rs`. Prints MISMATCH lines and "DONE cases N mismatches M".
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REF="$(cd "$MIG_ROOT/../terraria-reference" && pwd)"
export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"
OUT="$MIG_ROOT/reports/hit-tile-diff"
RT="$OUT/rt"
mkdir -p "$OUT" "$RT"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)"
python3 - "$MIG_ROOT" "$OUT" <<'PY'
import sys, re
root, out = sys.argv[1], sys.argv[2]
h = open(root + '/tools/hit-tile-diff/Harness.cs').read()
src = open(root + '/pristine/Terraria/HitTile.cs', encoding='utf-8-sig').read().split('\n')
start = [i for i, l in enumerate(src) if l.startswith('public class HitTile')][0]
draw = [i for i, l in enumerate(src) if 'public void DrawFreshAnimations(SpriteBatch spriteBatch)' in l][0]
cls = src[start:draw] + ['}']
B = 'Terraria.PortDiag.HitTileBridge'
hooks = {
 'public int TryFinding(int x, int y, int hitType)': B + '.TryFinding(this, x, y, hitType, out int __r)) return __r',
 'public void TryClearingAndPruning(int x, int y, int hitType)': B + '.TryClearingAndPruning(this, x, y, hitType)) return',
 'public int HitObject(int x, int y, int hitType)': B + '.HitObject(this, x, y, hitType, out int __r)) return __r',
 'public void UpdatePosition(int tileId, int x, int y)': B + '.UpdatePosition(this, tileId, x, y)) return',
 'public int AddDamage(int tileId, int damageAmount, bool updateAmount = true)': B + '.AddDamage(this, tileId, damageAmount, updateAmount, out int __r)) return __r',
 'public void Clear(int tileId)': B + '.Clear(this, tileId)) return',
 'public void Prune()': B + '.Prune(this)) return',
 'public void ClearThisTile(int x, int y)': B + '.ClearThisTile(this, x, y)) return',
}
res = []
k = 0
n = 0
while k < len(cls):
    res.append(cls[k])
    if cls[k].strip() in hooks and cls[k].startswith('\tpublic'):
        assert cls[k + 1].strip() == '{'
        res.append(cls[k + 1]); res.append('\t\tif (H.Native && ' + B + '.Live && ' + hooks[cls[k].strip()] + ';'); k += 2; n += 1; continue
    k += 1
assert n == 8, n
U = open(root + '/pristine/Terraria/Utils.cs', encoding='utf-8-sig').read().split('\n')
def method(L, head):
    idx = [i for i, l in enumerate(L) if l.strip() == head]
    assert len(idx) == 1, head
    i, d, seen = idx[0], 0, False
    while True:
        d += L[i].count('{') - L[i].count('}')
        seen = seen or '{' in L[i]
        if seen and d == 0:
            return L[idx[0]:i + 1]
        i += 1
us = method(U, 'public static Vector2 ToRotationVector2(this float f)') + method(U, 'public static float NextFloat(this UnifiedRandom r)')
h = h.replace('#include_hittile', '\n'.join(res)).replace('#include_utils', '\n'.join(us))
open(out + '/Harness_full.cs', 'w').write(h)
PY
{
  echo "-nologo"; echo "-target:exe"; echo "-langversion:latest"; echo "-nullable-"; echo "-unsafe"; echo "-nostdlib+"
  echo "-nowarn:CS0219,CS0168,CS0649,CS0414,CS8321,CS0162,CS0169"
  echo "-out:$RT/Harness.exe"; echo "-main:Terraria.EntryPoint"
  for f in mscorlib System System.Core; do echo "-r:$REF/work/$f.dll"; done
  echo "-r:$REF/runtime/FNA.dll"
  echo "$OUT/Harness_full.cs"
  echo "$MIG_ROOT/csharp/common/PortDiag/HitTileBridge.cs"
} > "$OUT/build.rsp"
dotnet "$SDK_CSC" @"$OUT/build.rsp"
# The game's Mono loader runs <its own name>.exe from its directory: a copy named Harness.bin.x86_64 runs Harness.exe.
for f in monoconfig monomachineconfig mscorlib.dll System.dll System.Core.dll FNA.dll FNA.dll.config; do cp -r "$REF/runtime/$f" "$RT/"; done
cp "$REF/runtime/Terraria.bin.x86_64" "$RT/Harness.bin.x86_64"
ln -sfn "$REF/runtime/lib64" "$RT/lib64"
ln -sfn "$MIG_ROOT/rust/target/release/libterraria_rs.so" "$RT/libterraria_rs.so"
cd "$RT" && LD_LIBRARY_PATH="$RT:$MIG_ROOT/rust/target/release" ./Harness.bin.x86_64
