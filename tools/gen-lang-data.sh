#!/usr/bin/env bash
# Plan 70, 8b5: fills the localisation data folder (trs_lang::data) for the English culture: the game's embedded texts (pristine/) and what the
# original program says about them (reference/recorder/LangTables.cs). Nothing derived from the game is committed; the folder is outside the repository.
# Output: ${TRS_DATA:-$HOME/.local/share/terraria-rs}/lang/en-US (replaced as a whole, via a new folder and mv).
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PROBE="$(mktemp -d "$HOME/.cache/trs-tables.XXXXXX")"; trap 'rm -rf "$PROBE"' EXIT
"$MIG_ROOT/tools/record-tables.sh" "$PROBE" lang
DEST="${TRS_DATA:-$HOME/.local/share/terraria-rs}/lang/en-US"
mkdir -p "$(dirname "$DEST")"
TMP="${DEST}.new.$$"
rm -rf "$TMP"
mkdir -p "$TMP"
cp "$PROBE/resources.txt" "$TMP/resources.txt"
while IFS= read -r name; do
  [ -n "$name" ] || continue
  # Terraria.Localization.Content.en-US.json -> pristine/Terraria.Localization.Content.en-US.json
  [ -f "$MIG_ROOT/pristine/$name" ] || { echo "missing $MIG_ROOT/pristine/$name" >&2; exit 3; }
  cp "$MIG_ROOT/pristine/$name" "$TMP/$name"
done < "$PROBE/resources.txt"
cp "$PROBE/idfields.tsv" "$TMP/idfields.tsv"
grep -E '^(itemnet|npcnet)	' "$PROBE/names.tsv" > "$TMP/netids.tsv"
rm -rf "$DEST.old"
[ -d "$DEST" ] && mv "$DEST" "$DEST.old"
mv "$TMP" "$DEST"
rm -rf "$DEST.old"
echo "lang data: $DEST ($(wc -l < "$DEST/netids.tsv") net id lines)"
