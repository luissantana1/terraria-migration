#!/usr/bin/env bash
# Plan 74: counts what each world generation pass reaches. Needs reports/rewriter-bin (tools/rewriter/build.sh) and build-server/refs.rsp.
# Writes reports/worldgen-graph/: passes.txt, methods.tsv (lines, method, first pass, file), hooks.txt (already native), ext.txt (engine calls).
set -euo pipefail
M="$(cd "$(dirname "$0")/../.." && pwd)"; O="$M/reports/worldgen-graph"; mkdir -p "$O"
export DOTNET_ROOT="$HOME/.dotnet" PATH="$HOME/.dotnet:$PATH"
cp "$M"/reports/rewriter-bin/Microsoft.CodeAnalysis*.dll "$O/"
cp "$M/reports/rewriter-bin/rewriter.runtimeconfig.json" "$O/graph.runtimeconfig.json"
{ grep -v -e '^-out:' -e 'tools/rewriter/.*\.cs$' "$M/reports/rewriter-bin/build.rsp"; echo "-out:$O/graph.exe"; echo "$M/tools/worldgen-graph/Graph.cs"; } > "$O/build.rsp"
dotnet "$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)" @"$O/build.rsp"
cd "$O" && dotnet graph.exe "$M/build-server/refs.rsp" > passes.txt
awk -F'\t' '{t+=$1;n++}END{print n" methods, "t" lines"}' methods.tsv
