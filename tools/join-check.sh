#!/usr/bin/env bash
# Plan 76, 13-5: a player joins a server by the menu, and another hosts and plays, both by scripted clicks and with a visitor in the world; then a wrong password,
# a server that ends, Cancel, and a world of one's own after all that. About two minutes.
#   [ONLY=lost] tools/join-check.sh [OUT]     pictures and logs in OUT (default scratch-repro/join). Works on copies of the sandbox.
# Needs: (cd rust && cargo build --release -p trs_game -p trs_client --bins)
set -u
M="$(cd "$(dirname "$0")/.." && pwd)"; OUT="$(realpath -m "${1:-$M/scratch-repro/join}")"; B="$M/rust/target/release"
mkdir -p "$OUT"; S="$(mktemp -d "$HOME/.cache/join-check.XXXXXX")"; SRC="$HOME/.cache/ref-sandbox-1"
P="$(ls "$SRC"/Players/*.plr | head -1)"; W="$(ls "$SRC"/Worlds/*.wld | head -1)"
cp "$W" "$S/world.wld"; cp "$P" "$S/visitor.plr"
visit() { until grep -aq "listening on" "$1"; do sleep 0.5; done; sleep "$4"; "$B/game_pair_check" visit "127.0.0.1:$2" "$S/visitor.plr" --name=Visitor --password="$3" --ticks=2700; }
cap() { systemd-run --user --scope --quiet -p MemoryMax=6G "$@"; }
export -f visit; export S B
mkfifo "$S/console"; "$B/trs_server" -world "$S/world.wld" -port 17801 -password key -savedirectory "$S" < "$S/console" > "$OUT/server.log" 2>&1 &
SERVER=$!; exec 9> "$S/console"
if [ "${ONLY:-}" != lost ]; then
(SLOT=join PORT=27191 cap "$M/tools/new-world-check.sh" "$M/tools/capture/join.script" "$OUT/join" > "$OUT/join.txt" 2>&1) & J=$!
(TRS_SERVER_PORT=17802 SLOT=hostplay PORT=27192 cap "$M/tools/new-world-check.sh" "$M/tools/capture/hostplay.script" "$OUT/host" > "$OUT/host.txt" 2>&1) & H=$!
sleep 3
(cap timeout 90 bash -c "visit '$OUT/server.log' 17801 key 14" > "$OUT/visit-join.txt" 2>&1) &
(cap timeout 90 bash -c "visit '$OUT/host/client.log' 17802 '' 12" > "$OUT/visit-host.txt" 2>&1) &
wait $J $H; wait $(jobs -p | grep -vx $SERVER)
fi
N=$(grep -c "comes in" "$OUT/server.log")
(SLOT=join PORT=27191 cap "$M/tools/new-world-check.sh" "$M/tools/capture/lost.script" "$OUT/lost" > "$OUT/lost.txt" 2>&1) & L=$!
for _ in $(seq 60); do [ "$(grep -c "comes in" "$OUT/server.log")" -gt "$N" ] && break; sleep 0.5; done
sleep 2; echo exit >&9; exec 9>&-; wait $SERVER $L
rm -rf "$S" "$HOME/.cache/ref-sandbox-slots/join" "$HOME/.cache/ref-sandbox-slots/hostplay"
grep -ah "map saved\|map loaded\|servers was" "$OUT/join/client.log"
for f in join.txt host.txt lost.txt visit-join.txt visit-host.txt; do echo "== $f"; cat "$OUT/$f"; done
echo "== server"; tail -15 "$OUT/server.log"
