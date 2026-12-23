#!/usr/bin/env bash
# Plan 72, 10b-10a: differential check of the native NPC.HitEffect against the pristine C# method, on the game's own Mono runtime with the real
# FNA.dll (so Vector2, Color.Lerp and the float conversions are the game's). Builds tools/npc-hit-diff/Harness.cs with the pristine text pasted in
# (HitEffect cut after the last ported part, with the rewriter's hook; AI_113_WindyBalloon_GetSlaveNPC, AI_121_QueenSlime_GetDustColor, the Entity
# getters, the Utils helpers, Main.hslToRgb/hue2rgb, Dust.NewDustDirect/NewDustPerfect/CloneDust, Gore.NewGorePerfect/NewGoreDirect) and the real
# csharp/common/PortDiag/NpcHitBridge.cs against terraria-reference/work's Mono BCL, then runs it with a copy of the game's Mono loader in
# reports/npc-hit-diff/rt (the reference runtime is only read). Needs `cargo build --release -p terraria_rs`. NPC_HIT_ROUNDS sets the case
# count (default 30000). Prints MISMATCH lines and "DONE cases N mismatches M". Output goes to reports/npc-hit-diff/ (gitignored).
# NPC_HIT_MUTATE=1 runs the mutation check instead: every numeric literal of vanilla's HitEffect is changed in turn, and some case must then
# differ from the native result (SURVIVED lines name the pristine line and literal no case noticed).
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REF="$(cd "$MIG_ROOT/../terraria-reference" && pwd)"
export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"
OUT="$MIG_ROOT/reports/npc-hit-diff"
RT="$OUT/rt"
mkdir -p "$OUT" "$RT"
rm -f "$OUT"/job*.log
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)"
python3 - "$MIG_ROOT" "$OUT" "${NPC_HIT_MUTATE:-0}" <<'PY'
import re, sys
root, out, mutate = sys.argv[1], sys.argv[2], sys.argv[3] == '1'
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
assert full[cut].strip() == '}', full[cut]
if done == max(parts):
    body = list(full)
else:
    open_ = sum(l.count('{') - l.count('}') for l in full[:cut + 1])
    body = full[:cut + 1] + ['\t' * d + '}' for d in range(open_, 0, -1)]
if mutate:
    # Mutation mode: every numeric literal of HitEffect goes through H.M(id, literal), which changes the active one.
    ids = []
    def lit(m):
        ids.append((start + 1 + line, m.group(0)))
        return 'H.M(%d, %s)' % (len(ids) - 1, m.group(0))
    for line in range(3, len(body)):
        if re.search(r'^\s*case |\.A = |short num', body[line]):
            continue  # a constant or a narrow type is needed there
        body[line] = re.sub(r'(?<![\w.])\d+(?:\.\d+)?f?\b', lit, body[line])
    open(out + '/mutants.txt', 'w').write(''.join('%d %s\n' % x for x in ids))
sig = ['\t\tif (!active)', '\t\t{', '\t\t\treturn;', '\t\t}']
k = next(i for i in range(len(body)) if body[i:i + 4] == sig)
B = 'Terraria.PortDiag.NpcHitBridge'
body.insert(k + 4, '\t\tif (H.Native && ' + B + '.Live && (H.Full ? ' + B + '.HitEffect(this, hitDirection, dmg) : ' + B + '.HitEffectUpTo(this, hitDirection, dmg))) return;')
ns = body + method(N, 'public bool RedHatSkeletronAdjustmentsEnabled()') + method(N, 'public NPC AI_113_WindyBalloon_GetSlaveNPC()') + method(N, 'public static Color AI_121_QueenSlime_GetDustColor()')
es = []
for hd in ('public Vector2 Center', 'public Vector2 Right', 'public Vector2 Left', 'public Vector2 Top', 'public Vector2 Bottom', 'public Vector2 Size', 'public Rectangle Hitbox', 'public float Distance(Vector2 Other)'):
    es += method(E, hd)
us = []
for hd in ('public static Vector2 RotatedBy(this Vector2 spinningpoint, double radians, Vector2 center = default(Vector2))',
           'public static float NextFloat(this UnifiedRandom r)', 'public static float NextFloatDirection(this UnifiedRandom r)',
           'public static Vector2 NextVector2Unit(this UnifiedRandom r, float startRotation = 0f, float rotationRange = MathF.PI * 2f)',
           'public static Vector2 NextVector2Circular(this UnifiedRandom r, float circleHalfWidth, float circleHalfHeight)',
           'public static Vector2 ToRotationVector2(this float f)', 'public static Vector2 TopLeft(this Rectangle r)',
           'public static bool HasNaNs(this Vector2 vec)', 'public static T SelectRandom<T>(UnifiedRandom random, params T[] choices)',
           'public static Vector2 RotatedByRandom(this Vector2 spinninpoint, double maxRadians)', 'public static Point ToTileCoordinates(this Vector2 vec)',
           'public static Vector2 RandomVector2(UnifiedRandom random, float min, float max)', 'public static int ToDirectionInt(this bool value)', 'public static void PoofOfSmoke(Vector2 position)'):
    us += method(U, hd)
hs = method(M, 'public static Microsoft.Xna.Framework.Color hslToRgb(float Hue, float Saturation, float Luminosity, byte a = byte.MaxValue)') + method(M, 'public static double hue2rgb(double c, double t1, double t2)')
ds = method(D, 'public static Dust NewDustPerfect(Vector2 Position, int Type, Vector2? Velocity = null, int Alpha = 0, Color newColor = default(Color), float Scale = 1f)')
ds += method(D, 'public static Dust NewDustDirect(Vector2 Position, int Width, int Height, int Type, float SpeedX = 0f, float SpeedY = 0f, int Alpha = 0, Color newColor = default(Color), float Scale = 1f)')
ds += method(D, 'public static Dust CloneDust(int dustIndex)') + method(D, 'public static Dust CloneDust(Dust rf)')
gs = method(G, 'public static Gore NewGorePerfect(Vector2 Position, Vector2 Velocity, int Type, float Scale = 1f)') + method(G, 'public static Gore NewGoreDirect(Vector2 Position, Vector2 Velocity, int Type, float Scale = 1f)')
ids_text = open(root + '/pristine/Terraria/ID/NPCID.cs', encoding='utf-8-sig').read()
sets = ['public static readonly bool[] %s = H.Set(%s);' % (n, re.search(r'public static bool\[\] %s = Factory\.CreateBoolSet\(([^)]*)\);' % n, ids_text).group(1).replace('false, ', '')) for n in ('IsGoldCritter', 'IsTownPet')]
for tag, b in (('#include_sets', sets), ('#include_npc', ns), ('#include_entity', es), ('#include_utils', us), ('#include_hsl', hs), ('#include_dust', ds), ('#include_gore', gs)):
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
# NPC_HIT_JOBS processes (default: half the cores) with their own seeds share the rounds.
cd "$RT"
JOBS="${NPC_HIT_JOBS:-$(( ($(nproc) + 1) / 2 ))}"
PIDS=()
for j in $(seq 1 "$JOBS"); do
  NPC_HIT_JOB="$j" NPC_HIT_JOBS="$JOBS" LD_LIBRARY_PATH="$RT:$MIG_ROOT/rust/target/release" ./Harness.bin.x86_64 > "$OUT/job$j.log" 2>&1 &
  PIDS+=($!)
done
RC=0
for p in "${PIDS[@]}"; do wait "$p" || RC=1; done
for j in $(seq 1 "$JOBS"); do grep -h "MISMATCH" -A2 "$OUT/job$j.log" | head -9 || true; grep -hE "^SURVIVED|not live|^Unhandled|Exception" "$OUT/job$j.log" || true; done
grep -hE "^(DONE|MUTANTS|native)" "$OUT"/job*.log
exit $RC
