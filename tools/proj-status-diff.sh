#!/usr/bin/env bash
# Plan 72, 10b-9e: differential check of the native Projectile.StatusPlayer, StatusPvP and SelfHurtPlayers against the pristine C# methods.
# Builds a console program from tools/proj-status-diff/Harness.cs with the pristine method text pasted in (Projectile.cs StatusPvP 11762-12020,
# StatusPlayer 12124-12405, ApplyBuffTo 12407-12414, SelfHurtPlayers 15106-15146, IsDamageDodgeable 15148-15156; Main.cs DamageVar 67622-67649)
# and the rewriter's hook at the head of the three methods, plus the real csharp/common/PortDiag/ProjStatusBridge.cs; runs the managed and the
# native body (libterraria_rs.so, `cargo build --release -p terraria_rs`) on the same random stream and player state for every projectile type
# 0-1199, 120 rounds of random flags, and compares every draw and managed call. Prints MISMATCH lines and "DONE cases N ... mismatches M".
# Output goes to reports/proj-status-diff/ (gitignored).
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"
OUT="$MIG_ROOT/reports/proj-status-diff"
mkdir -p "$OUT"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)"
FW="$(ls -d /usr/share/dotnet/shared/Microsoft.NETCore.App/*/ | head -1)"
FWVER="$(ls "$HOME"/.dotnet/shared/Microsoft.NETCore.App | tail -1)"
python3 - "$MIG_ROOT" "$OUT" <<'PY'
import sys
root, out = sys.argv[1], sys.argv[2]
h = open(root + '/tools/proj-status-diff/Harness.cs').read()
p = open(root + '/pristine/Terraria/Projectile.cs', encoding='utf-8-sig').read().split('\n')
m = open(root + '/pristine/Terraria/Main.cs', encoding='utf-8-sig').read().split('\n')
def span(lines, start, head):
    assert head in lines[start - 1], (head, lines[start - 1])
    i, d, seen = start - 1, 0, False
    while True:
        d += lines[i].count('{') - lines[i].count('}')
        seen = seen or '{' in lines[i]
        if seen and d == 0:
            return lines[start - 1:i + 1]
        i += 1
B = 'Terraria.PortDiag.ProjStatusBridge'
def hook(body, stmt):
    assert body[1].strip() == '{'
    return [body[0], body[1], '\t\tif (H.Native && ' + B + '.Live && ' + stmt + ') return;'] + body[2:]
pvp = hook(span(p, 11762, 'public void StatusPvP(int i)'), B + '.StatusPvP(this, i)')
pl = hook(span(p, 12124, 'public void StatusPlayer(Player player)'), B + '.StatusPlayer(this, player)')
ab = span(p, 12407, 'public void ApplyBuffTo(Player player, int buffType, int buffTime)')
sh = span(p, 15106, 'private void SelfHurtPlayers()')
sh[0] = sh[0].replace('private void', 'public void')
sh = hook(sh, B + '.SelfHurtPlayers(this)')
dd = span(p, 15148, 'public bool IsDamageDodgeable()')
dv = span(m, 67622, 'public static int DamageVar(float dmg, float luck = 0f)')
h = h.replace('#include_methods', '\n'.join(pvp + pl + ab + sh + dd)).replace('#include_damagevar', '\n'.join(dv))
open(out + '/Harness_full.cs', 'w').write(h)
PY
{
  echo "-nologo"; echo "-target:exe"; echo "-langversion:latest"; echo "-nullable-"; echo "-unsafe"
  echo "-nowarn:CS0219,CS0168,CS0649,CS0414,CS8321,CS0162,CS0169"
  echo "-out:$OUT/harness.exe"; echo "-main:Terraria.EntryPoint"
  for f in "$FW"*.dll; do echo "-r:$f"; done
  echo "$OUT/Harness_full.cs"
  echo "$MIG_ROOT/csharp/common/PortDiag/ProjStatusBridge.cs"
} > "$OUT/build.rsp"
dotnet "$SDK_CSC" @"$OUT/build.rsp"
cat > "$OUT/harness.runtimeconfig.json" <<JSON
{ "runtimeOptions": { "tfm": "net10.0", "framework": { "name": "Microsoft.NETCore.App", "version": "$FWVER" } } }
JSON
export LD_LIBRARY_PATH="$MIG_ROOT/rust/target/release"
dotnet "$OUT/harness.exe"
