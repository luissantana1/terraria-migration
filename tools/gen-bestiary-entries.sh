#!/usr/bin/env bash
# Regenerates rust/crates/trs_ui/src/bestiary_entries.tsv (gitignored): vanilla's bestiary database (plan 72, 10a.9 item 2), written by the original
# program (reference/recorder/BestiaryDump.cs) and checked by tools/gen-bestiary-entries.py.   gen-bestiary-entries.sh [--check]
set -euo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"; S="$(mktemp -d "$HOME/.cache/trs-tables.XXXXXX")"; trap 'rm -rf "$S"' EXIT
"$M/tools/record-tables.sh" "$S"
python3 "$M/tools/gen-bestiary-entries.py" "$S/bestiary.tsv" "$@"
