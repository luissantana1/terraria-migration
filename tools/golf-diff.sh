#!/usr/bin/env bash
# Plan 72, 10b-9g2: differential check of the native Player.TryPlacingAGolfBallNearANearbyTee (with GetPreferredGolfBallToUse),
# GolfHelper.IsPlayerHoldingClub and GolfHelper.ContactListener.PutBallInCup_TextAndEffects / EmitGolfballExplosion against the pristine C#, on the
# game's own Mono runtime with the real FNA.dll. Builds tools/golf-diff/Harness.cs with the pristine text and the rewriter's hooks pasted in, plus
# the real GolfTeeBridge.cs and ProjBurstBridge.cs, against terraria-reference/work's Mono BCL; runs it with a copy of the game's Mono loader in
# reports/golf-diff/rt. Needs `cargo build --release -p terraria_rs`. Prints MISMATCH lines and "DONE cases N ... mismatches M".
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REF="$(cd "$MIG_ROOT/../terraria-reference" && pwd)"
export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"
OUT="$MIG_ROOT/reports/golf-diff"
RT="$OUT/rt"
mkdir -p "$OUT" "$RT"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)"
python3 - "$MIG_ROOT" "$OUT" <<'PY'
import sys
root, out = sys.argv[1], sys.argv[2]
h = open(root + '/tools/golf-diff/Harness.cs').read()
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
GB, PB = 'Terraria.PortDiag.GolfTeeBridge', 'Terraria.PortDiag.ProjBurstBridge'
P, U, M, D, F, W, C, G = (lines(n) for n in ('Player.cs', 'Utils.cs', 'Main.cs', 'Dust.cs', 'Framing.cs', 'WorldGen.cs', 'Collision.cs', 'GameContent/Golf/GolfHelper.cs'))
pl = hook(method(P, 'public bool TryPlacingAGolfBallNearANearbyTee(Vector2 placePosition)'), GB + '.Live && ' + GB + '.TryPlaceBall(this, placePosition, out bool __r)) return __r')
pl += method(P, 'public void GetPreferredGolfBallToUse(out int projType)')
gh = method(G, 'public static bool IsPlayerHoldingClub(Player player)')
gh = [gh[0], gh[1], '\t\tif (H.Native && ' + GB + '.Live) return ' + GB + '.IsHoldingClub(player);'] + gh[2:]
ct = hook(method(G, 'public static void PutBallInCup_TextAndEffects(Point hitLocation, int plr, int numberOfHits, int projid)'), GB + '.Live && ' + PB + '.Live && ' + PB + '.CupTextAndEffects(hitLocation, plr, numberOfHits, projid)) return')
ct += hook(method(G, 'public static void EmitGolfballExplosion(Vector2 Center)'), GB + '.Live && ' + PB + '.Live && ' + PB + '.GolfExplosion(Center)) return')
us = []
for head in ('public static Vector2 ToRotationVector2(this float f)', 'public static float NextFloat(this UnifiedRandom r)', 'public static float NextFloatDirection(this UnifiedRandom r)',
             'public static Vector2 NextVector2Circular(this UnifiedRandom r, float circleHalfWidth, float circleHalfHeight)',
             'public static Vector2 NextVector2Unit(this UnifiedRandom r, float startRotation = 0f, float rotationRange = MathF.PI * 2f)',
             'public static Point ToTileCoordinates(this Vector2 vec)', 'public static Vector2 ToWorldCoordinates(this Point p, float autoAddX = 8f, float autoAddY = 8f)',
             'public static Vector2 ToVector2(this Point p)', 'public static T Clamp<T>(T value, T min, T max) where T : IComparable<T>'):
    us += method(U, head)
hs = method(M, 'public static Microsoft.Xna.Framework.Color hslToRgb(float Hue, float Saturation, float Luminosity, byte a = byte.MaxValue)') + method(M, 'public static double hue2rgb(double c, double t1, double t2)')
ds = method(D, 'public static Dust NewDustPerfect(Vector2 Position, int Type, Vector2? Velocity = null, int Alpha = 0, Color newColor = default(Color), float Scale = 1f)')
for tag, b in (('#include_player', pl), ('#include_golfhelper', gh), ('#include_contact', ct), ('#include_utils', us), ('#include_hsl', hs), ('#include_dust', ds),
               ('#include_framing', method(F, 'public static Tile GetTileSafely(int i, int j)')), ('#include_inworld', method(W, 'public static bool InWorld(int x, int y, int fluff = 0)')),
               ('#include_collision', method(C, 'public static bool InTileBounds(int x, int y, int lx, int ly, int hx, int hy)'))):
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
  echo "$MIG_ROOT/csharp/common/PortDiag/GolfTeeBridge.cs"; echo "$MIG_ROOT/csharp/common/PortDiag/ProjBurstBridge.cs"
} > "$OUT/build.rsp"
dotnet "$SDK_CSC" @"$OUT/build.rsp"
# The game's Mono loader runs <its own name>.exe from its directory: a copy named Harness.bin.x86_64 runs Harness.exe.
for f in monoconfig monomachineconfig mscorlib.dll System.dll System.Core.dll FNA.dll FNA.dll.config; do cp -r "$REF/runtime/$f" "$RT/"; done
cp "$REF/runtime/Terraria.bin.x86_64" "$RT/Harness.bin.x86_64"
ln -sfn "$REF/runtime/lib64" "$RT/lib64"
ln -sfn "$MIG_ROOT/rust/target/release/libterraria_rs.so" "$RT/libterraria_rs.so"
cd "$RT" && LD_LIBRARY_PATH="$RT:$MIG_ROOT/rust/target/release" ./Harness.bin.x86_64
