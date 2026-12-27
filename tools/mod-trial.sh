#!/usr/bin/env bash
# Plan 82, 14-0: what a mod's AI costs, baked and in WASM. Builds the test mod, then runs the crowds of plan 77 one after the other (nothing else should run). 2-3 min.
#   tools/mod-trial.sh SAVES WORLD.wld PLAYER.plr [HOST_BEFORE]     SAVES: a copy, never the real ones. HOST_BEFORE: a trs_host without the hooks, to compare
# Needs `cargo build --release -p trs_game --features wasm --bin trs_host`. RUNS=3
set -euo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"; H="$M/rust/target/release/trs_host"
(cd "$M/rust/mods/walker" && cargo build -q --release --offline --target wasm32-unknown-unknown --target-dir "$M/rust/target/mods")
export TRS_MOD_WASM="$M/rust/target/mods/wasm32-unknown-unknown/release/walker.wasm"
for crowd in "200,0 900" "200,1000 400"; do
  read -r c n <<< "$crowd"
  for r in $(seq "${RUNS:-3}"); do
    for how in before none baked copied asked; do
      p="$H"; t=(); case $how in before) p="${4:-}"; [ -n "$p" ] || continue ;; none) ;; *) t=(--mod-trial "$how") ;; esac
      "$p" -world "$2" -savedirectory "$1" --character "$3" --ticks "$n" --crowd "$c" "${t[@]}" 2>&1 | awk -v k="$c $how" '/^\[(PRINT|MOD)\]|tick.*mean|ready after/{print k ": " $0}'
    done
  done
done
