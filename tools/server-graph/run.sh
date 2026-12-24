#!/usr/bin/env bash
# Plan 75: counts the C# the server still needs. Needs reports/rewriter-bin (tools/rewriter/build.sh) and build-server/refs.rsp. About 30 s.
# Writes reports/server-graph/: methods.tsv (lines, method, reached from, file; "WG:" = same name in trs_worldgen), hooks.txt (already native).
set -euo pipefail
M="$(cd "$(dirname "$0")/../.." && pwd)"; O="$M/reports/server-graph"; mkdir -p "$O"
export DOTNET_ROOT="$HOME/.dotnet" PATH="$HOME/.dotnet:$PATH"
cp "$M"/reports/rewriter-bin/Microsoft.CodeAnalysis*.dll "$O/"
cp "$M/reports/rewriter-bin/rewriter.runtimeconfig.json" "$O/graph.runtimeconfig.json"
# The names of trs_worldgen's functions, as C# writes them (without underscores, compared without case).
grep -rhoE 'fn [A-Za-z_0-9]+' "$M/rust/crates/trs_worldgen/src" --include='*.rs' | awk '{gsub("_","",$2); print tolower($2)}' | sort -u > "$O/wgfns.txt"
{ grep -v -e '^-out:' -e 'tools/rewriter/.*\.cs$' "$M/reports/rewriter-bin/build.rsp"; echo "-out:$O/graph.exe"; echo "$M/tools/server-graph/Graph.cs"; } > "$O/build.rsp"
dotnet "$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)" @"$O/build.rsp" | { grep -v ': warning ' || true; }
cd "$O" && dotnet graph.exe "$M/build-server/refs.rsp"
awk -F'\t' '$3~/^WG:/{w+=$1;next} /Recipe.SetupRecipes/{next} {t+=$1;n++} END{print "left: "t" lines in "n" methods; in trs_worldgen by name: "w}' methods.tsv
