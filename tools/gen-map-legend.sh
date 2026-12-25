#!/usr/bin/env bash
# Regenerates rust/crates/trs_lang/src/map_legend.tsv: the names on the map (`Lang.GetMapObjectName` per tile and option) as the original program
# builds them (plan 72, 10a.6 follow-up item 4). Gitignored: derived from the game, never committed.
set -euo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"; S="$(mktemp -d "$HOME/.cache/trs-tables.XXXXXX")"; trap 'rm -rf "$S"' EXIT
"$M/tools/record-tables.sh" "$S"
DEST="$M/rust/crates/trs_lang/src/map_legend.tsv"
cp "$S/maplegend.tsv" "$DEST.new"; mv "$DEST.new" "$DEST"
echo "map legend: $DEST ($(wc -l < "$DEST") names)"
