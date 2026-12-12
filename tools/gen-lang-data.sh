#!/usr/bin/env bash
# Plan 70, 8b5: fills the localisation data folder (trs_lang::data) for the English culture from the install's derived
# sources. Usage: tools/gen-lang-data.sh <probe lang-out folder>  (the folder LangProbe.cs wrote: resources.txt,
# idfields.tsv, names.tsv). The English JSON files are copied from host/ (the rewriter's copy of the game's embedded
# resources, not tracked by git). Nothing derived from the game is committed; the folder is outside the repository.
# Output: ${TRS_DATA:-$HOME/.local/share/terraria-rs}/lang/en-US (replaced as a whole, via a new folder and mv).
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PROBE="${1:?usage: gen-lang-data.sh <probe lang-out folder>}"
DEST="${TRS_DATA:-$HOME/.local/share/terraria-rs}/lang/en-US"
mkdir -p "$(dirname "$DEST")"
TMP="${DEST}.new.$$"
rm -rf "$TMP"
mkdir -p "$TMP"
cp "$PROBE/resources.txt" "$TMP/resources.txt"
while IFS= read -r name; do
  [ -n "$name" ] || continue
  # Terraria.Localization.Content.en-US.json -> host/Terraria.Localization.Content.en-US.json
  [ -f "$MIG_ROOT/host/$name" ] || { echo "missing $MIG_ROOT/host/$name" >&2; exit 3; }
  cp "$MIG_ROOT/host/$name" "$TMP/$name"
done < "$PROBE/resources.txt"
cp "$PROBE/idfields.tsv" "$TMP/idfields.tsv"
grep -E '^(itemnet|npcnet)	' "$PROBE/names.tsv" > "$TMP/netids.tsv"
rm -rf "$DEST.old"
[ -d "$DEST" ] && mv "$DEST" "$DEST.old"
mv "$TMP" "$DEST"
rm -rf "$DEST.old"
echo "lang data: $DEST ($(wc -l < "$DEST/netids.tsv") net id lines)"
