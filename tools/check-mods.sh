#!/bin/bash
# Looks at a set of mods without a window: reads it, starts the game with it, makes one of each new thing and lets each mod's code run for a while.
#   tools/check-mods.sh FOLDER        FOLDER holds the mods (as Saves/Mods does). Ends with 0 when all is well, 1 when something is not.
set -euo pipefail
[ $# -eq 1 ] || { sed -n 2,3p "$0"; exit 2; }
R="$(cd "$(dirname "$0")/.." && pwd)/rust"
H="${TRS_HOST:-$R/target/release/trs_host}"
[ -x "$H" ] || { echo "$H is missing: cargo build --release --offline -p trs_game --bin trs_host"; exit 2; }
exec "$H" --check-mods "$(cd "$1" && pwd)"
