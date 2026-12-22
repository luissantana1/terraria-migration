#!/usr/bin/env bash
# Plan 72, 10b-9h2e: differential check of the native small player, mount and chest methods (terraria_rs player_misc) against the pristine C#:
# Player.ChangeDir, RemoveAllGrapplingHooks, PlayerNoSpaceTeleport, QuickMinecart, QuickMinecartSnap (with Collision.GetTilesIn and
# Framing.GetTileSafely), WorldGen.IsRope (both overloads, with GetRopeEnds and InWorld), Mount.CanMount, TryDismountWithResult,
# NPC.BigMimicSummonCheck and Projectile.GasTrapCheck, on the game's own Mono with the real FNA.dll. Builds tools/player-misc-diff/Harness.cs with those
# texts pasted in plus the real PlayerMiscBridge.cs and the generated PlayerVisualFields.g.cs; runs it with a copy of the game's Mono loader in
# reports/player-misc-diff/rt. Needs `cargo build --release -p terraria_rs`. Prints MISMATCH lines and "DONE cases N mismatches M".
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
REF="$(cd "$MIG_ROOT/../terraria-reference" && pwd)"
export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"
OUT="$MIG_ROOT/reports/player-misc-diff"
RT="$OUT/rt"
mkdir -p "$OUT" "$RT"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)"
python3 - "$MIG_ROOT" "$OUT" <<'PY'
import sys
root, out = sys.argv[1], sys.argv[2]
h = open(root + '/tools/player-misc-diff/Harness.cs').read()
def lines(name):
    return open(root + '/pristine/Terraria/' + name, encoding='utf-8-sig').read().split('\n')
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
B = 'Terraria.PortDiag.PlayerMiscBridge'
def hook(b, stmt):
    assert b[1].strip() == '{'
    return [b[0], b[1], '\t\tif (H.Native && ' + B + '.Live && ' + B + '.' + stmt + ';'] + b[2:]
P = lines('Player.cs')
player = hook(method(P, 'public void ChangeDir(int dir)'), 'ChangeDir(this, dir)) return')
player += hook(method(P, 'public void RemoveAllGrapplingHooks()'), 'RemoveAllGrapplingHooks(this)) return')
player += hook(method(P, 'public void PlayerNoSpaceTeleport()'), 'PlayerNoSpaceTeleport(this)) return')
player += hook(method(P, 'private void QuickMinecart()'), 'QuickMinecart(this)) return')
player += hook(method(P, 'private bool QuickMinecartSnap()'), 'QuickMinecartSnap(this, out bool __snap)) return __snap')
W = lines('WorldGen.cs')
world = method(W, 'public static bool IsRope(int x, int y, int rangeToCheck = 5)')
world += hook(method(W, 'public static bool IsRope(int x, int y, out int topRopeY, out int bottomRopeY, int rangeToCheck = 5)'), 'IsRope(x, y, rangeToCheck, out bool __rope, out topRopeY, out bottomRopeY)) return __rope')
world += method(W, 'public static void GetRopeEnds(int x, int y, out int topRopeY, out int bottomRopeY, bool treatEmptyAsTheRopeEnd = false, int rangeToCheck = 5)')
world += method(W, 'public static bool InWorld(int x, int y, int fluff = 0)')
M = lines('Mount.cs')
mount = hook(method(M, 'public bool CanMount(int m, Player mountingPlayer)'), 'CanMount(this, m, mountingPlayer, out bool __canMount)) return __canMount')
mount += hook(method(M, 'public DismountCheckResult TryDismountWithResult(Player mountedPlayer)'), 'TryDismountWithResult(this, mountedPlayer, out DismountCheckResult __dismount)) return __dismount')
npc = hook(method(lines('NPC.cs'), 'public static bool BigMimicSummonCheck(int x, int y, Player user)'), 'BigMimicSummonCheck(x, y, user, out bool __mimic)) return __mimic')
proj = hook(method(lines('Projectile.cs'), 'public static bool GasTrapCheck(int x, int y, Player user)'), 'GasTrapCheck(x, y, user, out bool __gas)) return __gas')
coll = method(lines('Collision.cs'), 'public static List<Point> GetTilesIn(Vector2 TopLeft, Vector2 BottomRight)')
fr = method(lines('Framing.cs'), 'public static Tile GetTileSafely(int i, int j)')
for tag, b in (('#include_player', player), ('#include_worldgen', world), ('#include_mount', mount), ('#include_npc', npc), ('#include_projectile', proj), ('#include_collision', coll), ('#include_framing', fr)):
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
  echo "$MIG_ROOT/csharp/common/PortDiag/PlayerMiscBridge.cs"; echo "$MIG_ROOT/csharp/common/PortDiag/PlayerVisualFields.g.cs"
} > "$OUT/build.rsp"
dotnet "$SDK_CSC" @"$OUT/build.rsp"
# The game's Mono loader runs <its own name>.exe from its directory: a copy named Harness.bin.x86_64 runs Harness.exe.
for f in monoconfig monomachineconfig mscorlib.dll System.dll System.Core.dll FNA.dll FNA.dll.config; do cp -r "$REF/runtime/$f" "$RT/"; done
cp "$REF/runtime/Terraria.bin.x86_64" "$RT/Harness.bin.x86_64"
ln -sfn "$REF/runtime/lib64" "$RT/lib64"
ln -sfn "$MIG_ROOT/rust/target/release/libterraria_rs.so" "$RT/libterraria_rs.so"
cd "$RT" && LD_LIBRARY_PATH="$RT:$MIG_ROOT/rust/target/release" ./Harness.bin.x86_64
