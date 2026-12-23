#!/usr/bin/env bash
# Plan 72, 10b-10c/d: differential check of the native NPC per-tick effects (UpdateNPC_BuffApplyVFX, TeleportVisuals, CritterSounds, CastLights,
# IdleSounds, UpdateAltTexture) and NPCLoot against the pristine C# methods, on the game's own Mono runtime with the real FNA.dll. Same build and
# options as tools/npc-hit-diff.sh with NPC_VFX_ROUNDS (default 60000), NPC_VFX_JOBS, NPC_VFX_TYPES, NPC_VFX_IDS, NPC_VFX_METHOD (0-6) and NPC_VFX_MUTATE=1 (every
# numeric literal of the seven methods is changed in turn and some case must notice). Output: reports/npc-vfx-diff/ (gitignored).
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REF="$(cd "$MIG_ROOT/../terraria-reference" && pwd)"
export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"
OUT="$MIG_ROOT/reports/npc-vfx-diff"
RT="$OUT/rt"
mkdir -p "$OUT" "$RT"
rm -f "$OUT"/job*.log
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)"
python3 - "$MIG_ROOT" "$OUT" "${NPC_VFX_MUTATE:-0}" <<'PY'
import re, sys
root, out, mutate = sys.argv[1], sys.argv[2], sys.argv[3] == '1'
h = open(root + '/tools/npc-vfx-diff/Harness.cs').read()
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
N, U, M, D, G, E = (lines(n) for n in ('NPC.cs', 'Utils.cs', 'Main.cs', 'Dust.cs', 'Gore.cs', 'Entity.cs'))
B = 'Terraria.PortDiag.NpcVfxBridge'
METHODS = [('private void UpdateNPC_BuffApplyVFX()', 'BuffApplyVfx'), ('private void UpdateNPC_TeleportVisuals()', 'TeleportVisuals'),
           ('private void UpdateNPC_CritterSounds()', 'CritterSounds'), ('private void UpdateNPC_CastLights()', 'CastLights'), ('public void IdleSounds()', 'IdleSounds'),
           ('public void UpdateAltTexture()', 'UpdateAltTexture'), ('private void MakeTransitionEffectsForTextureChanges(int oldAltTexture, int currentAltTexture)', None),
           ('public void NPCLoot()', 'NpcLoot')]
ns, ids = [], []
for head, name in METHODS:
    body = method(N, head)
    start = N.index('\t' + head)
    if mutate:
        # Every numeric literal goes through H.M(id, literal), which changes the active one.
        def lit(m):
            ids.append((start + 1 + line, m.group(0)))
            return 'H.M(%d, %s)' % (len(ids) - 1, m.group(0))
        for line in range(2, len(body)):
            if re.search(r'^\s*case |0 == 0', body[line]):
                continue
            body[line] = body[line].replace('0.75f, 0)', '0.75f, (byte)0)')
            body[line] = re.sub(r'(?<![\w.])\d+(?:\.\d+)?f?\b', lit, body[line])
    if name:
        body.insert(2, '\t\tif (H.Native && ' + B + '.Live && ' + B + '.' + name + '(this)) return;')
    ns += body
open(out + '/mutants.txt', 'w').write(''.join('%d %s\n' % x for x in ids))
ns += method(N, 'public static bool ShouldBestiaryGirlBeLycantrope()') + method(N, 'public Rectangle getRect()')
P, L = lines('Projectile.cs'), lines('GameContent/PortalHelper.cs')
ps = method(P, 'public static Color GetLightningColor(int type)')
po = method(L, 'public static Color GetPortalColor(int colorIndex)') + method(L, 'public static Color GetPortalColor(int player, int portal)')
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
           'public static Vector2 NextVector2FromRectangle(this UnifiedRandom r, Rectangle rect)', 'public static Vector2 RandomVector2(UnifiedRandom random, float min, float max)', 'public static int ToDirectionInt(this bool value)', 'public static void PoofOfSmoke(Vector2 position)'):
    us += method(U, hd)
hs = method(M, 'public static Microsoft.Xna.Framework.Color hslToRgb(float Hue, float Saturation, float Luminosity, byte a = byte.MaxValue)') + method(M, 'public static double hue2rgb(double c, double t1, double t2)')
ds = method(D, 'public static Dust NewDustPerfect(Vector2 Position, int Type, Vector2? Velocity = null, int Alpha = 0, Color newColor = default(Color), float Scale = 1f)')
ds += method(D, 'public static Dust NewDustDirect(Vector2 Position, int Width, int Height, int Type, float SpeedX = 0f, float SpeedY = 0f, int Alpha = 0, Color newColor = default(Color), float Scale = 1f)')
ds += method(D, 'public static Dust CloneDust(int dustIndex)') + method(D, 'public static Dust CloneDust(Dust rf)')
gs = method(G, 'public static Gore NewGorePerfect(Vector2 Position, Vector2 Velocity, int Type, float Scale = 1f)') + method(G, 'public static Gore NewGoreDirect(Vector2 Position, Vector2 Velocity, int Type, float Scale = 1f)')
ids_text = open(root + '/pristine/Terraria/ID/NPCID.cs', encoding='utf-8-sig').read()
sets = ['public static readonly bool[] %s = H.Set(%s);' % (n, re.search(r'public static bool\[\] %s = Factory\.CreateBoolSet\(([^)]*)\);' % n, ids_text).group(1).replace('false, ', '')) for n in ('IsGoldCritter', 'IsTownPet')]
for tag, b in (('#include_projectile', ps), ('#include_portal', po), ('#include_sets', sets), ('#include_npc', ns), ('#include_entity', es), ('#include_utils', us), ('#include_hsl', hs), ('#include_dust', ds), ('#include_gore', gs)):
    assert h.count(tag) == 1, tag
    h = h.replace(tag, '\n'.join(b))
open(out + '/Harness_full.cs', 'w').write(h)
print('harness: %d methods, %d literals' % (len(METHODS), len(ids)))
PY
{
  echo "-nologo"; echo "-target:exe"; echo "-langversion:latest"; echo "-nullable-"; echo "-unsafe"; echo "-nostdlib+"
  echo "-nowarn:CS0219,CS0168,CS0649,CS0414,CS8321,CS0162,CS0169"
  echo "-out:$RT/Harness.exe"; echo "-main:Terraria.EntryPoint"
  for f in mscorlib System System.Core; do echo "-r:$REF/work/$f.dll"; done
  echo "-r:$REF/runtime/FNA.dll"
  echo "$OUT/Harness_full.cs"
  echo "$MIG_ROOT/csharp/common/PortDiag/NpcHitBridge.cs"
  echo "$MIG_ROOT/csharp/common/PortDiag/NpcVfxBridge.cs"
} > "$OUT/build.rsp"
dotnet "$SDK_CSC" @"$OUT/build.rsp"
# The game's Mono loader runs <its own name>.exe from its directory: a copy named Harness.bin.x86_64 runs Harness.exe.
for f in monoconfig monomachineconfig mscorlib.dll System.dll System.Core.dll FNA.dll FNA.dll.config; do cp -r "$REF/runtime/$f" "$RT/"; done
cp "$REF/runtime/Terraria.bin.x86_64" "$RT/Harness.bin.x86_64"
ln -sfn "$REF/runtime/lib64" "$RT/lib64"
ln -sfn "$MIG_ROOT/rust/target/release/libterraria_rs.so" "$RT/libterraria_rs.so"
# NPC_VFX_JOBS processes (default: half the cores) with their own seeds share the rounds.
cd "$RT"
JOBS="${NPC_VFX_JOBS:-$(( ($(nproc) + 1) / 2 ))}"
PIDS=()
for j in $(seq 1 "$JOBS"); do
  NPC_VFX_JOB="$j" NPC_VFX_JOBS="$JOBS" LD_LIBRARY_PATH="$RT:$MIG_ROOT/rust/target/release" ./Harness.bin.x86_64 > "$OUT/job$j.log" 2>&1 &
  PIDS+=($!)
done
RC=0
for p in "${PIDS[@]}"; do wait "$p" || RC=1; done
for j in $(seq 1 "$JOBS"); do grep -h "MISMATCH" -A2 "$OUT/job$j.log" | head -9 || true; grep -hE "^SURVIVED|not live|^Unhandled|Exception" "$OUT/job$j.log" || true; done
grep -hE "^(DONE|MUTANTS|native)" "$OUT"/job*.log
exit $RC
