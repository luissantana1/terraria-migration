#!/usr/bin/env bash
# Plan 76, 13-3 and 13-4: a server and its players in one program, over a line in memory and over TCP, two scenes at a time. About a minute.
#   tools/pair-check.sh WORLD.wld PLAYER.plr [TICKS]     (copies, please; both are only read)
# Needs: (cd rust && cargo build --release -p trs_game --bin game_pair_check)
set -u
W=$(realpath "$1"); P=$(realpath "$2"); N=${3:-7200}
cd "$(dirname "$0")/.." || exit 2
OUT=$(mktemp -d "${TMPDIR:-/tmp}/pair-check.XXXXXX")
one() {
  systemd-run --user --scope --quiet -p MemoryMax=6G timeout 120 rust/target/release/game_pair_check "$2" "$W" "$P" "${@:3}" > "$OUT/$1.txt" 2> "$OUT/$1.err"
  echo "$1: $(tail -1 "$OUT/$1.txt")"
}
one work work --ticks="$N" & one fight fight --ticks="$N" & wait
one work-slow work --ticks="$N" --seed=4 --delay=30 --jitter=20 & one fight-slow fight --ticks="$N" --seed=2 --delay=15 --jitter=10 & wait
one work-again work --ticks="$N" & one doors doors & wait
one mistake work --ticks=900 --mistake & one work-tcp work --tcp --ticks=3000 & wait
one wire wire & one hostile hostile --ticks=9000 & wait
one among among & one traffic traffic --players=16 --tcp --npcs=150 & wait
last() { tail -1 "$OUT/$1.txt"; }
R=0
for n in work fight work-slow fight-slow doors work-tcp wire among; do last $n | grep -q "everything is equal" || { R=1; grep "^  " "$OUT/$n.txt" | tail -12; }; done
[ "$(last work | grep -o '[0-9a-f]*$')" = "$(last work-again | grep -o '[0-9a-f]*$')" ] || { echo "the same run twice was not the same"; R=1; }
last mistake | grep -q "differences" || { echo "the planted mistake was not found"; R=1; }
last hostile | grep -q "the server stands" || { echo "guests who send rubbish harm the server"; R=1; }
last traffic | grep -q "everybody stayed" || { echo "players were lost in the crowd"; R=1; }
echo "$([ $R = 0 ] && echo "all equal" || echo "DIFFERENCES") ($OUT)"
exit $R
