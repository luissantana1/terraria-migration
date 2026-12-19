#!/usr/bin/env bash
# Regenerates rust/crates/trs_ui/src/bestiary_entries.tsv (gitignored): vanilla's bestiary database, dumped by the
# server at startup (plan 72, 10a.9 item 2). Two runs on a slot copy (BESTIARY_DUMP set; the real saves and the sandbox
# originals are not touched: run-oracle-server.sh works on ~/.cache/ref-sandbox-slots/slotN), which must be equal, then
# tools/gen-bestiary-entries.py validates and writes the table. Needs the server built with the bestiary-dump hook
# (tools/rewriter --mode bestiary-dump --apply, then tools/build-server.sh).
#
#   tools/gen-bestiary-entries.sh [slot]     slot 1..8, default 3 (the slot's port is 7777+slot)
#
# Scratch files go to scratch-repro/bestiary-gen/ (no /tmp).
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SLOT="${1:-3}"
[[ "$SLOT" =~ ^[1-8]$ ]] || { echo "slot must be 1..8" >&2; exit 2; }
WORK="$MIG_ROOT/scratch-repro/bestiary-gen"
mkdir -p "$WORK"
export DOTNET_ROOT="$HOME/.dotnet"
for run in a b; do
  env -u TRS_HOST_PORT BESTIARY_DUMP="$WORK/$run.tsv" ORACLE_SLOT="$SLOT" \
    "$MIG_ROOT/tools/run-oracle-server.sh" Kingdom_of_Hoodlums "$WORK/$run-run.txt" 2 > "$WORK/$run.log" 2>&1 \
    || { echo "run $run failed; tail of $WORK/$run.log:" >&2; tail -5 "$WORK/$run.log" >&2; exit 3; }
  [ -s "$WORK/$run.tsv" ] || { echo "run $run wrote no dump (is the server built with the bestiary-dump hook?)" >&2; exit 3; }
done
cmp -s "$WORK/a.tsv" "$WORK/b.tsv" || { echo "the two dumps differ: $WORK/a.tsv and $WORK/b.tsv" >&2; exit 5; }
echo "dumps equal ($(md5sum < "$WORK/a.tsv" | cut -c1-12))"
python3 "$MIG_ROOT/tools/gen-bestiary-entries.py" "$WORK/a.tsv"
