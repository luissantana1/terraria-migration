#!/usr/bin/env bash
# Plan 76, 13-7: the server program by itself. Side by side: one server from a config file that makes its world, takes commands, bans a visitor, and is started
# again with that world; and one whose world is made, chosen and deleted at the console. About a minute.
#   tools/server-check.sh [OUT]     logs in OUT (default scratch-repro/server)
# Needs: (cd rust && cargo build --release -p trs_game --bins)
set -u
M="$(cd "$(dirname "$0")/.." && pwd)"; OUT="$(realpath -m "${1:-$M/scratch-repro/server}")"; B="$M/rust/target/release"
mkdir -p "$OUT"; rm -f "$OUT"/*.log; S="$(mktemp -d "$HOME/.cache/server-check.XXXXXX")"; trap 'rm -rf "$S"' EXIT
cp "$(ls "$HOME"/.cache/ref-sandbox-1/Players/*.plr | head -1)" "$S/visitor.plr"
until_log() { for _ in $(seq 600); do grep -aq "$2" "$1" 2>/dev/null && return; sleep 0.1; done; echo "NEVER in $(basename "$1"): $2"; }
serve() { systemd-run --user --scope --quiet -p MemoryMax=4G timeout 170 "$B/trs_server" "$@"; }
visit() { timeout 60 "$B/game_pair_check" visit 127.0.0.1:17811 "$S/visitor.plr" "$@"; }

config() {
    cat > "$S/server.txt" <<C
# a remark
world=$S/made/Made.wld
autocreate=1
worldname=From a File
seed=a server seed
difficulty=2
port=17811
maxplayers=5
password=key%20word
motd=Welcome, visitor
banlist=$S/bans.txt
journeypermission_godmode=0
C
    mkfifo "$S/in"; serve -config "$S/server.txt" -port 1 -savedirectory "$S/a" < "$S/in" > "$OUT/config.log" 2>&1 & local p=$!
    exec 9> "$S/in"; until_log "$OUT/config.log" "listening on"
    visit --name=Stranger --password=wrong --ticks=60 > "$OUT/wrong.log" 2>&1
    visit --name=Visitor "--password=key word" --ticks=900 > "$OUT/visitor.log" 2>&1 & local v=$!
    until_log "$OUT/config.log" "Visitor has joined"; sleep 2
    for l in help playing time noon time maxplayers port version motd seed password "say Hello all" "kick nobody" nonsense settle save "password new" "ban visitor"; do echo "$l" >&9; sleep 0.1; done
    wait $v; sleep 1
    visit --name=Again --password=new --ticks=60 > "$OUT/banned.log" 2>&1
    echo playing >&9; echo exit >&9; exec 9>&-; wait $p; echo "ended with $?" >> "$OUT/config.log"
    echo "seed" | serve -world "$S/made/Made.wld" -port 17812 -savedirectory "$S/a" > "$OUT/again.log" 2>&1 & p=$!
    until_log "$OUT/again.log" "World Seed"; kill -INT "$(pgrep -f "trs_server -world $S/made/Made.wld" | tail -1)"; wait $p; echo "ended with $?" >> "$OUT/again.log"
    ls "$S/made" > "$OUT/files.log"; cat "$S/bans.txt" >> "$OUT/files.log"
}
console() {
    # New: small, expert, crimson, a name that is too long and a good one, a seed, option 10 on and off; then delete a copy, and choose: 3 players, a port, no router, no password.
    mkdir -p "$S/b/Worlds"; cp "$HOME/.cache/ref-sandbox-1/Worlds/The_Dope_Base.wld" "$S/b/Worlds/"
    printf '%s\n' n 7 1 2 3 "A name that is much too long for it" "By Hand" 12345 10 10 "" "d 2" n "d 2" y 1 3 17813 n "" maxplayers seed exit |
        serve -savedirectory "$S/b" > "$OUT/console.log" 2>&1
    echo "ended with $?" >> "$OUT/console.log"; ls "$S/b/Worlds" >> "$OUT/console.log"
}
config & console & wait
BAD=0; has() { grep -aqF -- "$2" "$OUT/$1.log" || { echo "MISSING in $1: $2"; BAD=1; }; }
has config "Seed: a server seed, Width: 4200, Height: 1200, Evil: -1, Difficulty: 2"; has config "listening on 0.0.0.0:17811"; has config "wrong password"
has config "Visitor has joined."; has config "<Visitor> hello from a visitor"; has config "Visitor (127.0.0.1:"; has config "1 player connected."; has config "Time: 12:00 PM"
has config "Player limit: 5"; has config "Port: 17811"; has config "MOTD: Welcome, visitor"; has config "a server seed"; has config "Password: key word"; has config "<Server> Hello all"
has config "nobody is called nobody"; has config "Invalid command."; has config "Displays the world seed."; has config "Visitor has left."; has config "No players connected."; has config "ended with 0"
has visitor "heard: Welcome, visitor"; has visitor "heard: <Server> Hello all"; has visitor "sent away"; has visitor "Banned from server."
has banned "You are banned"; has files "Made.wld.bak"; has files "//Visitor"; has files "127.0.0.1"
has again "World Seed: 1.3."; has again "a server seed"; has again "ended with 0"
has console "Width: 4200, Height: 1200, Evil: 1, Difficulty: 1"; has console "too long"; has console "Player limit: 3"; has console "World Seed: 1.2.2.0.12345"; has console "ended with 0"; has console "By_Hand.wld"
tail -4 "$OUT/console.log" | grep -q Dope && { echo "the deleted world is still there"; BAD=1; }
grep -aHn "EXCEPTION\|panicked\|NOT SAVED" "$OUT"/*.log && BAD=1
[ $BAD = 0 ] && echo "the server program does all of it ($OUT)"; exit $BAD
