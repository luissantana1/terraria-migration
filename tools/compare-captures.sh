#!/bin/bash
# Pairs the frames of a port capture and a vanilla capture (plan 72, "10a vanilla-capture compare"); output in
# scratch-repro/visual/compare/<date>/<scene>/ with index.md and index.html. usage: tools/compare-captures.sh [scene] [date]
set -u
MT=/home/luis/games/Terraria-port-decomp/terraria-migration
SCENE=${1:-surface}
DATE=${2:-2026-12-20}
cd "$MT/rust" && timeout 99 cargo build --release -p trs_client --example compare_captures 2>&1 | grep -E "^error" -A6
"$MT/rust/target/release/examples/compare_captures" "$MT/scratch-repro/visual/capture/port-$SCENE" "$MT/scratch-repro/visual/capture/vanilla-$SCENE" "$MT/scratch-repro/visual/compare/$DATE/$SCENE" "$SCENE $DATE"
