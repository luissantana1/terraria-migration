#!/usr/bin/env bash
# Plan 72, 10b-9b: differential check of the native KillTile_GetItemDrops against the pristine C# method.
# Builds a console program from pristine/Terraria/WorldGen.cs 64608-66743 (the method text, stubs for Tile, Main, NPC, Player and the helpers it
# calls, which log every call and draw like the real ones), plus the real csharp/common/PortDiag/TileDropsBridge.cs, runs vanilla and the native
# path (libterraria_rs.so from `cargo build --release -p terraria_rs`) over every tile type, frame sweeps, includeLargeObjectDrops, net modes, world
# flags, the closest player's flags and five random streams, and compares the out values, the helper calls in order, the tile writes, the bee NPCs and
# every draw. Prints MISMATCH lines and "DONE cases N mismatches M". Output goes to reports/tile-drops-diff/ (gitignored).
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"
OUT="$MIG_ROOT/reports/tile-drops-diff"
mkdir -p "$OUT"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)"
FW="$(ls -d /usr/share/dotnet/shared/Microsoft.NETCore.App/*/ | head -1)"
FWVER="$(ls "$HOME"/.dotnet/shared/Microsoft.NETCore.App | tail -1)"
python3 - "$MIG_ROOT" "$OUT" <<'PY'
import sys
root, out = sys.argv[1], sys.argv[2]
h = open(root + '/tools/tile-drops-diff/Harness.cs').read()
src = open(root + '/pristine/Terraria/WorldGen.cs').read().split('\n')
method = '\n'.join(src[64607:66743]) + '\n'
assert 'KillTile_GetItemDrops' in src[64607]
helpers = '\n'.join(src[66744:66760]) + '\n' + '\n'.join(src[66827:66840]) + '\n'
assert 'SetGemTreeDrops' in src[66744] and 'KillTile_ShouldDropSeeds' in src[66827]
open(out + '/Harness_full.cs', 'w').write(h.replace('#include_method', method + helpers))
PY
{
  echo "-nologo"; echo "-target:exe"; echo "-langversion:latest"; echo "-nullable-"; echo "-unsafe"
  echo "-nowarn:CS0219,CS0168,CS0649,CS0414,CS8321,CS0162,CS0169,CS0108"
  echo "-out:$OUT/harness.exe"
  for f in "$FW"*.dll; do echo "-r:$f"; done
  echo "$OUT/Harness_full.cs"
  echo "$MIG_ROOT/csharp/common/PortDiag/TileDropsBridge.cs"
} > "$OUT/build.rsp"
dotnet "$SDK_CSC" @"$OUT/build.rsp"
cat > "$OUT/harness.runtimeconfig.json" <<JSON
{ "runtimeOptions": { "tfm": "net10.0", "framework": { "name": "Microsoft.NETCore.App", "version": "$FWVER" } } }
JSON
export LD_LIBRARY_PATH="$MIG_ROOT/rust/target/release"
dotnet "$OUT/harness.exe"
