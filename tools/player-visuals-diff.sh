#!/usr/bin/env bash
# Plan 72, 10b-9h2d: differential check of the native player visuals against the pristine C# (UpdateVisibleAccessories with its two helpers,
# SetArmorEffectVisuals, ApplyArmorSoundAndDustChanges, ShouldDrawFootball, SetMatch) and unit 58's managed glue (the hermes, football and mount-block
# code of csharp/common/PortDiag/PlayerUnit58Player.cs), on the game's own Mono with the real FNA.dll. Builds tools/player-visuals-diff/Harness.cs with
# those texts pasted in plus the real PlayerVisualsBridge.cs and the generated PlayerVisualFields.g.cs; runs it with a copy of the game's Mono loader
# in reports/player-visuals-diff/rt. Needs `cargo build --release -p terraria_rs`. Prints MISMATCH lines and "DONE cases N mismatches M".
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REF="$(cd "$MIG_ROOT/../terraria-reference" && pwd)"
export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"
OUT="$MIG_ROOT/reports/player-visuals-diff"
RT="$OUT/rt"
mkdir -p "$OUT" "$RT"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)"
python3 - "$MIG_ROOT" "$OUT" <<'PY'
import sys, re
root, out = sys.argv[1], sys.argv[2]
h = open(root + '/tools/player-visuals-diff/Harness.cs').read()
P = open(root + '/pristine/Terraria/Player.cs', encoding='utf-8-sig').read().split('\n')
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
B = 'Terraria.PortDiag.PlayerVisualsBridge'
def hook(b, stmt):
    assert b[1].strip() == '{'
    return [b[0], b[1], '\t\tif (H.Native && ' + B + '.Live && ' + stmt + ';'] + b[2:]
ms = hook(method(P, 'private void UpdateVisibleAccessories()'), B + '.UpdateVisibleAccessories(this)) return')
ms += method(P, 'private bool ItemIsVisuallyIncompatible(Item item)') + method(P, 'private void UpdateVisibleAccessory(int itemSlot, Item item)')
ms += hook(method(P, 'public void SetArmorEffectVisuals(Player drawPlayer)'), B + '.SetArmorEffectVisuals(this, drawPlayer)) return')
ms += hook(method(P, 'public void ApplyArmorSoundAndDustChanges()'), B + '.ApplyArmorSoundAndDustChanges(this)) return')
ms += hook(method(P, 'public bool ShouldDrawFootball()'), B + '.ShouldDrawFootball(this, out bool __f)) return __f')
ms += hook(method(P, 'public static int SetMatch(SetMatchRequest request, ref bool somethingSpecial)'), B + '.SetMatch(request, ref somethingSpecial, out int __m)) return __m')
U = open(root + '/csharp/common/PortDiag/PlayerUnit58Player.cs').read().split('\n')
def case_body(label):
    k = [i for i, l in enumerate(U) if l.strip() == 'case %d:' % label]
    assert len(k) == 1, label
    out_ = []
    i = k[0] + 1
    while U[i].strip() != 'handled = true;':
        t = U[i].strip()
        if not t.startswith('//') and 'PlayerVisualsBridge' not in t:
            out_.append(U[i])
        i += 1
    return out_
hermes = ['\t\t\tPlayer p = this;'] + [l.replace('(_pfApplySoundDust ??= typeof(Player).GetMethod("ApplyArmorSoundAndDustChanges", BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic)).Invoke(p, null);', 'p.ApplyArmorSoundAndDustChanges();') for l in case_body(258103)]
assert not any('Invoke' in l for l in hermes), hermes
football = case_body(258105)
mb = method(U, 'private static void PlayerFrameMountBlock(Player p)')
mb[0] = mb[0].replace('private static', 'public static')
for tag, b in (('#include_methods', ms), ('#include_hermes', hermes), ('#include_football', football), ('#include_mountblock', mb)):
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
  echo "$MIG_ROOT/csharp/common/PortDiag/PlayerVisualsBridge.cs"; echo "$MIG_ROOT/csharp/common/PortDiag/PlayerVisualFields.g.cs"
} > "$OUT/build.rsp"
dotnet "$SDK_CSC" @"$OUT/build.rsp"
# The game's Mono loader runs <its own name>.exe from its directory: a copy named Harness.bin.x86_64 runs Harness.exe.
for f in monoconfig monomachineconfig mscorlib.dll System.dll System.Core.dll FNA.dll FNA.dll.config; do cp -r "$REF/runtime/$f" "$RT/"; done
cp "$REF/runtime/Terraria.bin.x86_64" "$RT/Harness.bin.x86_64"
ln -sfn "$REF/runtime/lib64" "$RT/lib64"
ln -sfn "$MIG_ROOT/rust/target/release/libterraria_rs.so" "$RT/libterraria_rs.so"
cd "$RT" && LD_LIBRARY_PATH="$RT:$MIG_ROOT/rust/target/release" ./Harness.bin.x86_64
