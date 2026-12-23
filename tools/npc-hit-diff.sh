#!/usr/bin/env bash
# Plan 72, 10b-10a: differential check of the native NPC.HitEffect against the pristine C# method, on the game's own Mono runtime with the real
# FNA.dll (so Vector2, Color.Lerp and the float conversions are the game's). Builds tools/npc-hit-diff/Harness.cs with the pristine text pasted in
# (HitEffect cut after the last ported part, with the rewriter's hook; AI_113_WindyBalloon_GetSlaveNPC, AI_121_QueenSlime_GetDustColor, the Entity
# getters, the Utils helpers, Main.hslToRgb/hue2rgb, Dust.NewDustDirect/NewDustPerfect/CloneDust, Gore.NewGorePerfect/NewGoreDirect) and the real
# csharp/common/PortDiag/NpcHitBridge.cs against terraria-reference/work's Mono BCL, then runs it with a copy of the game's Mono loader in
# reports/npc-hit-diff/rt (the reference runtime is only read). Needs `cargo build --release -p terraria_rs`. NPC_HIT_ROUNDS sets the case
# count (default 30000). Prints MISMATCH lines and "DONE cases N mismatches M". Output goes to reports/npc-hit-diff/ (gitignored).
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REF="$(cd "$MIG_ROOT/../terraria-reference" && pwd)"
export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"
OUT="$MIG_ROOT/reports/npc-hit-diff"
RT="$OUT/rt"
mkdir -p "$OUT" "$RT"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)"
python3 - "$MIG_ROOT" "$OUT" <<'PY'
import re, sys
root, out = sys.argv[1], sys.argv[2]
h = open(root + '/tools/npc-hit-diff/Harness.cs').read()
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
# The last line of the last ported part (tools/gen-npc-hit.py PARTS, as far as npc_hit::PARTS_DONE).
gen = open(root + '/tools/gen-npc-hit.py').read()
parts = {int(p): int(hi) for p, lo, hi in re.findall(r'\((\d), (\d+), (\d+)\)', gen.split('PARTS = [', 1)[1].split(']', 1)[0])}
done = int(re.search(r'pub const PARTS_DONE: u8 = (\d+);', open(root + '/rust/crates/terraria_rs/src/npc_hit/mod.rs').read()).group(1))
N, U, M, D, G, E = (lines(n) for n in ('NPC.cs', 'Utils.cs', 'Main.cs', 'Dust.cs', 'Gore.cs', 'Entity.cs'))
head = 'public void HitEffect(int hitDirection = 0, double dmg = 10.0)'
full = method(N, head)
start = N.index('\t' + head)
cut = parts[done] - 1 - start  # 0-based index of the part's last line within the method
assert full[cut].strip() == '}' and full[cut].startswith('\t\t}'), full[cut]
body = full[:cut + 1] + ['\t}']
sig = ['\t\tif (!active)', '\t\t{', '\t\t\treturn;', '\t\t}']
k = next(i for i in range(len(body)) if body[i:i + 4] == sig)
B = 'Terraria.PortDiag.NpcHitBridge'
body.insert(k + 4, '\t\tif (H.Native && ' + B + '.Live && (H.Full ? ' + B + '.HitEffect(this, hitDirection, dmg) : ' + B + '.HitEffectUpTo(this, hitDirection, dmg))) return;')
ns = body + method(N, 'public NPC AI_113_WindyBalloon_GetSlaveNPC()') + method(N, 'public static Color AI_121_QueenSlime_GetDustColor()')
es = []
for hd in ('public Vector2 Center', 'public Vector2 Right', 'public Vector2 Top', 'public Vector2 Bottom', 'public Vector2 Size', 'public Rectangle Hitbox', 'public float Distance(Vector2 Other)'):
    es += method(E, hd)
us = []
for hd in ('public static Vector2 RotatedBy(this Vector2 spinningpoint, double radians, Vector2 center = default(Vector2))',
           'public static float NextFloat(this UnifiedRandom r)', 'public static float NextFloatDirection(this UnifiedRandom r)',
           'public static Vector2 NextVector2Unit(this UnifiedRandom r, float startRotation = 0f, float rotationRange = MathF.PI * 2f)',
           'public static Vector2 NextVector2Circular(this UnifiedRandom r, float circleHalfWidth, float circleHalfHeight)',
           'public static Vector2 ToRotationVector2(this float f)', 'public static Vector2 TopLeft(this Rectangle r)',
           'public static bool HasNaNs(this Vector2 vec)', 'public static T SelectRandom<T>(UnifiedRandom random, params T[] choices)',
           'public static Vector2 RotatedByRandom(this Vector2 spinninpoint, double maxRadians)', 'public static Point ToTileCoordinates(this Vector2 vec)'):
    us += method(U, hd)
hs = method(M, 'public static Microsoft.Xna.Framework.Color hslToRgb(float Hue, float Saturation, float Luminosity, byte a = byte.MaxValue)') + method(M, 'public static double hue2rgb(double c, double t1, double t2)')
ds = method(D, 'public static Dust NewDustPerfect(Vector2 Position, int Type, Vector2? Velocity = null, int Alpha = 0, Color newColor = default(Color), float Scale = 1f)')
ds += method(D, 'public static Dust NewDustDirect(Vector2 Position, int Width, int Height, int Type, float SpeedX = 0f, float SpeedY = 0f, int Alpha = 0, Color newColor = default(Color), float Scale = 1f)')
ds += method(D, 'public static Dust CloneDust(int dustIndex)') + method(D, 'public static Dust CloneDust(Dust rf)')
gs = method(G, 'public static Gore NewGorePerfect(Vector2 Position, Vector2 Velocity, int Type, float Scale = 1f)') + method(G, 'public static Gore NewGoreDirect(Vector2 Position, Vector2 Velocity, int Type, float Scale = 1f)')
for tag, b in (('#include_npc', ns), ('#include_entity', es), ('#include_utils', us), ('#include_hsl', hs), ('#include_dust', ds), ('#include_gore', gs)):
    assert h.count(tag) == 1, tag
    h = h.replace(tag, '\n'.join(b))
open(out + '/Harness_full.cs', 'w').write(h)
print('harness: HitEffect through part a%d (pristine NPC.cs line %d)' % (done, parts[done]))
PY
{
  echo "-nologo"; echo "-target:exe"; echo "-langversion:latest"; echo "-nullable-"; echo "-unsafe"; echo "-nostdlib+"
  echo "-nowarn:CS0219,CS0168,CS0649,CS0414,CS8321,CS0162,CS0169"
  echo "-out:$RT/Harness.exe"; echo "-main:Terraria.EntryPoint"
  for f in mscorlib System System.Core; do echo "-r:$REF/work/$f.dll"; done
  echo "-r:$REF/runtime/FNA.dll"
  echo "$OUT/Harness_full.cs"
  echo "$MIG_ROOT/csharp/common/PortDiag/NpcHitBridge.cs"
} > "$OUT/build.rsp"
dotnet "$SDK_CSC" @"$OUT/build.rsp"
# The game's Mono loader runs <its own name>.exe from its directory: a copy named Harness.bin.x86_64 runs Harness.exe.
for f in monoconfig monomachineconfig mscorlib.dll System.dll System.Core.dll FNA.dll FNA.dll.config; do cp -r "$REF/runtime/$f" "$RT/"; done
cp "$REF/runtime/Terraria.bin.x86_64" "$RT/Harness.bin.x86_64"
ln -sfn "$REF/runtime/lib64" "$RT/lib64"
ln -sfn "$MIG_ROOT/rust/target/release/libterraria_rs.so" "$RT/libterraria_rs.so"
cd "$RT" && LD_LIBRARY_PATH="$RT:$MIG_ROOT/rust/target/release" ./Harness.bin.x86_64
