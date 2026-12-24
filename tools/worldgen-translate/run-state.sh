#!/usr/bin/env bash
# Plan 75, 15b-0: writes the state of the running game as Rust types into rust/crates/trs_game/src/state/, from state.txt, and the gameplay code of play.txt beside them. About 20 s.
#   run-state.sh [--check]     --check: only say whether the files there are what the translator writes
# Needs reports/rewriter-bin (tools/rewriter/build.sh) and build-pristine/refs.rsp (tools/build-pristine.sh).
set -euo pipefail
export DOTNET_ROOT="$HOME/.dotnet" PATH="$HOME/.dotnet:$PATH"
M="$(cd "$(dirname "$0")/../.." && pwd)"; H="$M/tools/worldgen-translate"; O="$M/reports/worldgen-translate"; OUT="$M/rust/crates/trs_game/src/state"
"$H/build.sh"
rm -rf "$O/state"; mkdir -p "$O/state"
dotnet "$O/translate.exe" "$M/build-pristine/refs.rsp" "$H/state.txt" "$O/state" state "$H/play.txt"
rustfmt --edition 2021 --config max_width=160,use_small_heuristics=Max "$O/state/mod.rs"
if [ "${1:-}" = --check ]; then
  diff -r "$O/state" "$OUT" > /dev/null && echo "the state files are up to date" || { echo "the state files differ from the translator's output" >&2; exit 1; }
else
  mkdir -p "$OUT"; rsync -r --checksum --delete "$O/state/" "$OUT/"
fi
