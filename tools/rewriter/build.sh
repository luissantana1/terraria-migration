#!/usr/bin/env bash
# Builds tools/rewriter against the SDK's own Roslyn DLLs, offline (no NuGet).
# Output goes to reports/rewriter-bin/, which is gitignored.
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
export DOTNET_ROOT="$HOME/.dotnet"
export PATH="$HOME/.dotnet:$PATH"
SDK_CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll 2>/dev/null | head -1)"
BIN="$(dirname "$SDK_CSC")"
OUT="$MIG_ROOT/reports/rewriter-bin"
mkdir -p "$OUT"
cp "$BIN/Microsoft.CodeAnalysis.dll" "$BIN/Microsoft.CodeAnalysis.CSharp.dll" "$OUT/"
cat > "$OUT/rewriter.runtimeconfig.json" <<'JSON'
{
  "runtimeOptions": {
    "tfm": "net10.0",
    "framework": { "name": "Microsoft.NETCore.App", "version": "10.0.13" }
  }
}
JSON
RSP="$OUT/build.rsp"
{
  echo "-nologo"
  echo "-target:exe"
  echo "-langversion:latest"
  echo "-nullable-"
  echo "-out:$OUT/rewriter.exe"
  echo "-r:$BIN/Microsoft.CodeAnalysis.dll"
  echo "-r:$BIN/Microsoft.CodeAnalysis.CSharp.dll"
  for f in /usr/share/dotnet/shared/Microsoft.NETCore.App/*/*.dll; do echo "-r:$f"; done
  find "$MIG_ROOT/tools/rewriter" -name '*.cs'
} > "$RSP"
set +e
dotnet "$SDK_CSC" @"$RSP" > "$OUT/build.log" 2>&1
STATUS=$?
set -e
ERRORS=$(grep -c ' error CS' "$OUT/build.log" || true)
echo "rewriter build exit=$STATUS errors=$ERRORS"
exit $STATUS
