#!/usr/bin/env bash
# Plan 72, 10b-9f part 2: differential check of the native Projectile.AI_147_Explosion, CreateGroundExplosion and DoRainbowCrystalStaffExplosion
# against the pristine C# methods, on the game's own Mono runtime with the real FNA.dll (so Vector2, Color.Lerp and the float conversions are the
# game's). Builds tools/proj-burst-diff/Harness.cs with the pristine text pasted in (the three methods with the rewriter's hooks, GetCeleb2Color,
# the Utils helpers, Main.hslToRgb/hue2rgb, Dust.NewDustPerfect/CloneDust, Gore.NewGoreDirect, Framing.GetTileSafely, WorldGen.InWorld) and the
# real csharp/common/PortDiag/ProjBurstBridge.cs against terraria-reference/work's Mono BCL, then runs it with a copy of the game's Mono loader in
# reports/proj-burst-diff/rt (the reference runtime is only read). Needs `cargo build --release -p terraria_rs`. Prints MISMATCH lines and
# "DONE cases N mismatches M". Output goes to reports/proj-burst-diff/ (gitignored).
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REF="$(cd "$MIG_ROOT/../terraria-reference" && pwd)"
export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"
OUT="$MIG_ROOT/reports/proj-burst-diff"
RT="$OUT/rt"
mkdir -p "$OUT" "$RT"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)"
python3 - "$MIG_ROOT" "$OUT" <<'PY'
import sys
root, out = sys.argv[1], sys.argv[2]
h = open(root + '/tools/proj-burst-diff/Harness.cs').read()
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
B = 'Terraria.PortDiag.ProjBurstBridge'
def hook(body, stmt):
    assert body[1].strip() == '{'
    return [body[0], body[1], '\t\tif (H.Native && ' + B + '.Live && ' + stmt + ') return;'] + body[2:]
P, U, M, D, G, F, W = (lines(n) for n in ('Projectile.cs', 'Utils.cs', 'Main.cs', 'Dust.cs', 'Gore.cs', 'Framing.cs', 'WorldGen.cs'))
ms = hook(method(P, 'private void AI_147_Explosion()'), B + '.Ai147Explosion(this)')
ms += method(P, 'public Color GetCeleb2Color()')
ms += hook(method(P, 'private void CreateGroundExplosion(float MAX_SPREAD, int fluff, int distFluff, int layerStart, int layerEnd, int layerJump)'), B + '.GroundExplosion(this, MAX_SPREAD, fluff, distFluff, layerStart, layerEnd, layerJump)')
ms += hook(method(P, 'private void DoRainbowCrystalStaffExplosion()'), B + '.RainbowExplosion(this)')
us = []
for head in ('public static Vector2 RotatedBy(this Vector2 spinningpoint, double radians, Vector2 center = default(Vector2))',
             'public static Vector2 RotatedByRandom(this Vector2 spinninpoint, double maxRadians)',
             'public static float NextFloat(this UnifiedRandom r)', 'public static float NextFloatDirection(this UnifiedRandom r)',
             'public static Vector2 SafeNormalize(this Vector2 v, Vector2 defaultValue)', 'public static bool HasNaNs(this Vector2 vec)',
             'public static Point ToTileCoordinates(this Vector2 vec)'):
    us += method(U, head)
hs = method(M, 'public static Microsoft.Xna.Framework.Color hslToRgb(float Hue, float Saturation, float Luminosity, byte a = byte.MaxValue)') + method(M, 'public static double hue2rgb(double c, double t1, double t2)')
ds = method(D, 'public static Dust NewDustPerfect(Vector2 Position, int Type, Vector2? Velocity = null, int Alpha = 0, Color newColor = default(Color), float Scale = 1f)')
ds += method(D, 'public static Dust CloneDust(int dustIndex)') + method(D, 'public static Dust CloneDust(Dust rf)')
gs = method(G, 'public static Gore NewGoreDirect(Vector2 Position, Vector2 Velocity, int Type, float Scale = 1f)')
fs = method(F, 'public static Tile GetTileSafely(int i, int j)')
ws = method(W, 'public static bool InWorld(int x, int y, int fluff = 0)')
for tag, body in (('#include_methods', ms), ('#include_utils', us), ('#include_hsl', hs), ('#include_dust', ds), ('#include_gore', gs), ('#include_framing', fs), ('#include_inworld', ws)):
    assert h.count(tag) == 1, tag
    h = h.replace(tag, '\n'.join(body))
open(out + '/Harness_full.cs', 'w').write(h)
PY
{
  echo "-nologo"; echo "-target:exe"; echo "-langversion:latest"; echo "-nullable-"; echo "-unsafe"; echo "-nostdlib+"
  echo "-nowarn:CS0219,CS0168,CS0649,CS0414,CS8321,CS0162,CS0169"
  echo "-out:$RT/Harness.exe"; echo "-main:Terraria.EntryPoint"
  for f in mscorlib System System.Core; do echo "-r:$REF/work/$f.dll"; done
  echo "-r:$REF/runtime/FNA.dll"
  echo "$OUT/Harness_full.cs"
  echo "$MIG_ROOT/csharp/common/PortDiag/ProjBurstBridge.cs"
} > "$OUT/build.rsp"
dotnet "$SDK_CSC" @"$OUT/build.rsp"
# The game's Mono loader runs <its own name>.exe from its directory: a copy named Harness.bin.x86_64 runs Harness.exe.
for f in monoconfig monomachineconfig mscorlib.dll System.dll System.Core.dll FNA.dll FNA.dll.config; do cp -r "$REF/runtime/$f" "$RT/"; done
cp "$REF/runtime/Terraria.bin.x86_64" "$RT/Harness.bin.x86_64"
ln -sfn "$REF/runtime/lib64" "$RT/lib64"
ln -sfn "$MIG_ROOT/rust/target/release/libterraria_rs.so" "$RT/libterraria_rs.so"
cd "$RT" && LD_LIBRARY_PATH="$RT:$MIG_ROOT/rust/target/release" ./Harness.bin.x86_64
