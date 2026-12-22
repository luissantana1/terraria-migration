#!/usr/bin/env bash
# Plan 72, 10b-9h2: differential check of the native WorldGen.KillWall_MakeWallDust and KillWall_PlaySounds (9h2a), KillWall, KillWall_CheckFailure,
# KillWall_DropItems and KillWall_GetItemDrops (9h2b) against the pristine C#. Builds
# tools/wall-kill-diff/Harness.cs with the pristine method text pasted in (the hooks guarded by WorldGen.Native) and the real WallKillBridge.cs,
# runs every wall type 0-399 over many random streams. Needs `cargo build --release -p terraria_rs`. Prints MISMATCH lines and
# "DONE cases N ... mismatches M". Output goes to reports/wall-kill-diff/ (gitignored).
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"
OUT="$MIG_ROOT/reports/wall-kill-diff"
mkdir -p "$OUT"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)"
FW="$(ls -d /usr/share/dotnet/shared/Microsoft.NETCore.App/*/ | head -1)"
FWVER="$(ls "$HOME"/.dotnet/shared/Microsoft.NETCore.App | tail -1)"
python3 - "$MIG_ROOT" "$OUT" <<'PY'
import sys
root, out = sys.argv[1], sys.argv[2]
h = open(root + '/tools/wall-kill-diff/Harness.cs').read()
L = open(root + '/pristine/Terraria/WorldGen.cs', encoding='utf-8-sig').read().split('\n')
def method(head):
    idx = [i for i, l in enumerate(L) if l.strip() == head]
    assert len(idx) == 1, head
    i, d, seen = idx[0], 0, False
    while True:
        d += L[i].count('{') - L[i].count('}')
        seen = seen or '{' in L[i]
        if seen and d == 0:
            return L[idx[0]:i + 1]
        i += 1
B = 'Terraria.PortDiag.WallKillBridge'
def hook(b, stmt):
    assert b[1].strip() == '{'
    return [b[0], b[1], '\t\tif (Native && ' + B + '.Live && ' + stmt + ') return;'] + b[2:]
m = hook(method('private static void KillWall_MakeWallDust(int i, int j, Tile tileCache)'), B + '.TryMakeWallDust(i, j, tileCache)')
m += hook(method('private static void KillWall_PlaySounds(int i, int j, Tile tileCache)'), B + '.TryPlaySounds(i, j, tileCache)')
m += hook(method('public static void KillWall(int i, int j, bool fail = false)'), B + '.TryKillWall(i, j, fail)')
cf = method('private static bool KillWall_CheckFailure(bool fail, Tile tileCache)')
m += [cf[0], cf[1], '\t\tif (Native && ' + B + '.Live && ' + B + '.TryCheckFailure(fail, tileCache, out bool __f)) return __f;'] + cf[2:]
m += hook(method('private static void KillWall_DropItems(int i, int j, Tile tileCache)'), B + '.TryDropItems(i, j, tileCache)')
gd = method('private static int KillWall_GetItemDrops(Tile tileCache)')
m += [gd[0], gd[1], '\t\tif (Native && ' + B + '.Live && ' + B + '.TryGetItemDrops(tileCache, out int __d)) return __d;'] + gd[2:]
assert h.count('#include_methods') == 1
open(out + '/Harness_full.cs', 'w').write(h.replace('#include_methods', '\n'.join(m)))
PY
{
  echo "-nologo"; echo "-target:exe"; echo "-langversion:latest"; echo "-nullable-"; echo "-unsafe"
  echo "-nowarn:CS0219,CS0168,CS0649,CS0414,CS8321,CS0162,CS0169"
  echo "-out:$OUT/harness.exe"
  for f in "$FW"*.dll; do echo "-r:$f"; done
  echo "$OUT/Harness_full.cs"
  echo "$MIG_ROOT/csharp/common/PortDiag/WallKillBridge.cs"
} > "$OUT/build.rsp"
dotnet "$SDK_CSC" @"$OUT/build.rsp"
cat > "$OUT/harness.runtimeconfig.json" <<JSON
{ "runtimeOptions": { "tfm": "net10.0", "framework": { "name": "Microsoft.NETCore.App", "version": "$FWVER" } } }
JSON
export LD_LIBRARY_PATH="$MIG_ROOT/rust/target/release"
dotnet "$OUT/harness.exe"
