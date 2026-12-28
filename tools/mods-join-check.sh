#!/usr/bin/env bash
# Plan 82, 14f: games with mods together: one joins a server from the Mods menu, another hosts from it, each with a visitor who has the mods; then one whose
# mods are not the server's. By scripted clicks, about two minutes.
#   tools/mods-join-check.sh [OUT]        pictures and logs in OUT (default scratch-repro/mods-join). Works on copies of the sandbox.
# Needs: (cd rust && cargo build --release -p trs_game -p trs_client --bins), and tools/build-mod.sh for rust/mods/hearth and rust/mods/frost.
set -u
M="$(cd "$(dirname "$0")/.." && pwd)"; OUT="$(realpath -m "${1:-$M/scratch-repro/mods-join}")"; B="$M/rust/target/release"
mkdir -p "$OUT"; S="$(mktemp -d "$HOME/.cache/mods-join.XXXXXX")"; SRC="$HOME/.cache/ref-sandbox-1"
mkdir -p "$S/a/Modded" "$S/b/Modded" "$S/a/Mods" "$S/b/Mods"
cp -r "$M/rust/mods/hearth" "$S/a/Mods/"; cp -r "$M/rust/mods/hearth" "$M/rust/mods/frost" "$S/b/Mods/"
cp "$(ls "$SRC"/Players/*.plr | head -1)" "$S/visitor.plr"; for w in a b; do cp "$(ls "$SRC"/Worlds/*.wld | head -1)" "$S/$w.wld"; done
visit() { until grep -aq "listening on .*:$2" "$1"; do sleep 0.5; done; sleep "$4"; TRS_PAIR_SAVES="$S/a/Modded" "$B/game_pair_check" visit "127.0.0.1:$2" "$S/visitor.plr" --name=Visitor --password="$3" --ticks=2700; }
cap() { systemd-run --user --scope --quiet -p MemoryMax=5G "$@"; }
export -f visit; export S B
mkfifo "$S/ca" "$S/cb"
"$B/trs_server" -world "$S/a.wld" -port 17811 -password key -savedirectory "$S/a/Modded" < "$S/ca" > "$OUT/server.log" 2>&1 & SA=$!; exec 8> "$S/ca"
(MODDED=1 MODS="$S/a/Mods" SLOT=modsjoin PORT=27193 cap "$M/tools/new-world-check.sh" "$M/tools/capture/modsjoin.script" "$OUT/join" > "$OUT/join.txt" 2>&1) & J=$!
(MODDED=1 MODS="$S/a/Mods" TRS_SERVER_PORT=17812 SLOT=modshost PORT=27194 cap "$M/tools/new-world-check.sh" "$M/tools/capture/modshost.script" "$OUT/host" > "$OUT/host.txt" 2>&1) & H=$!
sleep 3
(cap timeout 90 bash -c "visit '$OUT/server.log' 17811 key 14" > "$OUT/visit-join.txt" 2>&1) & V=$!
(cap timeout 90 bash -c "visit '$OUT/host/client.log' 17812 '' 12" > "$OUT/visit-host.txt" 2>&1) & X=$!
wait $J $H $V $X
# A visitor without any mods, and a window with fewer than the server.
timeout 30 "$B/game_pair_check" visit 127.0.0.1:17811 "$S/visitor.plr" --name=Plain --password=key --ticks=60 > "$OUT/visit-plain.txt" 2>&1
"$B/trs_server" -world "$S/b.wld" -port 17813 -savedirectory "$S/b/Modded" < "$S/cb" > "$OUT/server-other.log" 2>&1 & SB=$!; exec 9> "$S/cb"
until grep -aq "listening on" "$OUT/server-other.log" || ! kill -0 $SB; do sleep 0.5; done
MODDED=1 MODS="$S/a/Mods" SLOT=modsjoin PORT=27193 cap "$M/tools/new-world-check.sh" "$M/tools/capture/modsother.script" "$OUT/other" > "$OUT/other.txt" 2>&1
echo exit >&8; echo exit >&9; exec 8>&- 9>&-; wait $SA $SB
rm -rf "$S" "$HOME/.cache/ref-sandbox-slots/modsjoin" "$HOME/.cache/ref-sandbox-slots/modshost"
for f in join.txt host.txt other.txt visit-join.txt visit-host.txt visit-plain.txt; do echo "== $f"; cat "$OUT/$f"; done
echo "== server"; tail -12 "$OUT/server.log"
