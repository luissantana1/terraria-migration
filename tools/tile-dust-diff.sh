#!/usr/bin/env bash
# Plan 72, 10b-9a: differential check of the native KillTile_MakeTileDust against the pristine C# method.
# Builds a small console program from pristine/Terraria/WorldGen.cs 67340-69940 (the method text, with stubs for Tile, Dust, Main, Vector2,
# Color), plus the real csharp/common/PortDiag/TileDustSpawn.cs and TileDustBridge.cs, runs vanilla and the native path (libterraria_rs.so, built
# with `cargo build --release -p terraria_rs`) on about 35 million (tile type, frameX, frameY, liquid, tile map, random stream) cases and compares the
# NewDust call, the writes on Main.dust[n], the return value and every Main.rand draw. Prints MISMATCH lines and "DONE cases N mismatches M".
# Takes about two minutes. Output goes to reports/tile-dust-diff/ (gitignored).
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"
OUT="$MIG_ROOT/reports/tile-dust-diff"
mkdir -p "$OUT"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)"
FW="$(ls -d /usr/share/dotnet/shared/Microsoft.NETCore.App/*/ | head -1)"
FWVER="$(ls "$HOME"/.dotnet/shared/Microsoft.NETCore.App | tail -1)"
python3 - "$MIG_ROOT" "$OUT" <<'PY'
import re, sys
root, out = sys.argv[1], sys.argv[2]
h = open(root + '/tools/tile-dust-diff/Harness.cs').read()
src = open(root + '/pristine/Terraria/WorldGen.cs').read().split('\n')
method = '\n'.join(src[67339:69940]) + '\n'
assert 'KillTile_MakeTileDust' in method.split('\n')[0]
main = open(root + '/pristine/Terraria/Main.cs').read()
tables = '\n'.join('\t\t' + l.strip() for l in main.split('\n') if re.match(r'\s*tile(Stone|Moss|Alch)\[\d+\] = true;', l)) + '\n'
torch = open(root + '/pristine/Terraria/ID/TorchID.cs').read()
m = re.search(r'\tpublic static int\[\] Dust = new int\[24\]\n\t\{.*?\n\t\};\n', torch, re.S)
h = h.replace('#include_method', method).replace('#include_tables', tables).replace('#include_torch', m.group(0))
open(out + '/Harness_full.cs', 'w').write(h)
PY
{
  echo "-nologo"; echo "-target:exe"; echo "-langversion:latest"; echo "-nullable-"; echo "-unsafe"
  echo "-nowarn:CS0219,CS0168,CS0649,CS0414,CS8321,CS0162,CS0169"
  echo "-out:$OUT/harness.exe"
  for f in "$FW"*.dll; do echo "-r:$f"; done
  echo "$OUT/Harness_full.cs"
  echo "$MIG_ROOT/csharp/common/PortDiag/TileDustSpawn.cs"
  echo "$MIG_ROOT/csharp/common/PortDiag/TileDustBridge.cs"
} > "$OUT/build.rsp"
dotnet "$SDK_CSC" @"$OUT/build.rsp"
cat > "$OUT/harness.runtimeconfig.json" <<JSON
{ "runtimeOptions": { "tfm": "net10.0", "framework": { "name": "Microsoft.NETCore.App", "version": "$FWVER" } } }
JSON
export LD_LIBRARY_PATH="$MIG_ROOT/rust/target/release"
dotnet "$OUT/harness.exe"
