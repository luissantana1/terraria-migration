#!/usr/bin/env bash
# Plan 74, 15-1: translates the passes named in passes.txt into rust/crates/trs_worldgen/src/generated/.
#   run.sh [--check]     --check: only say whether the files there are what the translator writes
# Needs reports/rewriter-bin (tools/rewriter/build.sh) and build-pristine/refs.rsp (tools/build-pristine.sh).
set -euo pipefail
export DOTNET_ROOT="$HOME/.dotnet" PATH="$HOME/.dotnet:$PATH"
M="$(cd "$(dirname "$0")/../.." && pwd)"; H="$M/tools/worldgen-translate"; O="$M/reports/worldgen-translate"; OUT="$M/rust/crates/trs_worldgen/src/generated"
mkdir -p "$O/new"
if [ ! -e "$O/translate.exe" ] || [ "$H/Translate.cs" -nt "$O/translate.exe" ]; then
  cp "$M"/reports/rewriter-bin/Microsoft.CodeAnalysis*.dll "$O/"
  cp "$M/reports/rewriter-bin/rewriter.runtimeconfig.json" "$O/translate.runtimeconfig.json"
  { grep -v -e '^-out:' -e 'tools/rewriter/.*\.cs$' "$M/reports/rewriter-bin/build.rsp"; echo "-out:$O/translate.exe"; echo "-debug:embedded"; echo "$H/Translate.cs"; } > "$O/build.rsp"
  dotnet "$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)" @"$O/build.rsp" | { grep -v ': warning ' || true; }
fi
find "$O/new" -name '*.rs' -delete
dotnet "$O/translate.exe" "$M/build-pristine/refs.rsp" "$H/passes.txt" "$O/new"
rustfmt --edition 2021 --config max_width=160,use_small_heuristics=Max "$O/new/mod.rs"
if [ "${1:-}" = --check ]; then
  diff -r "$O/new" "$OUT" > /dev/null && echo "generated files are up to date" || { echo "the generated files differ from the translator's output" >&2; exit 1; }
else
  mkdir -p "$OUT"; rsync -r --checksum --delete "$O/new/" "$OUT/"
fi
