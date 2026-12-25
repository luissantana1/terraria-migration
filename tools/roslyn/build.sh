#!/usr/bin/env bash
# Builds one C# tool against the SDK's own Roslyn DLLs, offline (no NuGet): build.sh OUT.exe SOURCE.cs [csc option]...
# Skips the work when OUT.exe is newer than its source.
set -euo pipefail
export DOTNET_ROOT="$HOME/.dotnet" PATH="$HOME/.dotnet:$PATH"
OUT="$1"; SRC="$2"; shift 2
[ ! -e "$OUT" ] || [ "$SRC" -nt "$OUT" ] || exit 0
CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll 2>/dev/null | head -1)"; [ -n "$CSC" ] || { echo "csc.dll not found under ~/.dotnet/sdk" >&2; exit 2; }
BIN="$(dirname "$CSC")"; D="$(dirname "$OUT")"; mkdir -p "$D"
cp "$BIN/Microsoft.CodeAnalysis.dll" "$BIN/Microsoft.CodeAnalysis.CSharp.dll" "$D/"
FX="$(ls -d /usr/share/dotnet/shared/Microsoft.NETCore.App/* | sort -V | tail -1)"
echo "{ \"runtimeOptions\": { \"tfm\": \"net10.0\", \"framework\": { \"name\": \"Microsoft.NETCore.App\", \"version\": \"10.0.0\" } } }" > "${OUT%.exe}.runtimeconfig.json"
{ for o in -nologo -target:exe -langversion:latest -nullable- -debug:embedded "-out:$OUT" "-r:$BIN/Microsoft.CodeAnalysis.dll" "-r:$BIN/Microsoft.CodeAnalysis.CSharp.dll" "$@"; do echo "$o"; done
  for f in "$FX"/*.dll; do echo "-r:$f"; done; echo "$SRC"; } > "${OUT%.exe}.rsp"
dotnet "$CSC" @"${OUT%.exe}.rsp" > "${OUT%.exe}.build.log" 2>&1 || { grep ': error ' "${OUT%.exe}.build.log" | head -20 >&2; rm -f "$OUT"; exit 1; }
