#!/usr/bin/env bash
# Plan 90, 7: the game built for what it does most (profile-guided). Builds it with counters, plays recorded scenes with that, and builds it again with what
# was counted. For releases: about 20 minutes, 10 GB in ~/.cache/trs-pgo. The game itself stays the same; only its machine code is laid out otherwise.
#   tools/build-tuned.sh            everything; the programs then lie in ~/.cache/trs-pgo/use/x86_64-unknown-linux-gnu/release
#   tools/build-tuned.sh gen|record|use     one part of it
#   TUNE_MODS=FOLDER     mods (as in Saves/Mods) that are played too; without them what serves mods is not known to be busy
#   tools/build-appimage.sh packs them with TUNED=1
# Needs llvm-profdata (package llvm), not older than the compiler's LLVM. The scenes run on copies of the sandbox, never on real saves.
set -euo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"; P="$HOME/.cache/trs-pgo"; T=x86_64-unknown-linux-gnu; SB="$HOME/.cache/ref-sandbox-1"; mkdir -p "$P"
exec 8> "$P/lock"; flock -n 8 || { echo "another one is running"; exit 1; }
command -v llvm-profdata > /dev/null || { echo "llvm-profdata is missing (package llvm)"; exit 2; }
build() { # FOLDER FLAGS
  (cd "$M/rust" && RUSTFLAGS="$2" nice cargo build --release --offline -j "${JOBS:-8}" --target $T --target-dir "$P/$1" -p trs_setup -p trs_client -p trs_game --bins --features trs_client/audio) > "$P/$1.log" 2>&1 8>&- ||
    { grep -A8 '^error' "$P/$1.log" | head -40; exit 1; }
}
gen() { rm -rf "$P/raw"; build gen "-Cprofile-generate=$P/raw"; }
record() {
  local B="$P/gen/$T/release" S="$P/saves" L="$P/scenes" m; rm -rf "$S" "$L" "$P/raw"; mkdir -p "$L" "$P/raw"; cp -a "$SB" "$S"
  export LLVM_PROFILE_FILE="$P/raw/%m_%p.profraw" TRS_CLIENT_BIN="$B/trs_client" TRS_HOST_BIN="$B/trs_host"
  host() { local n=$1; shift; timeout 300 "$TRS_HOST_BIN" -world "$S/$1/Worlds/$2" -savedirectory "$S/$1" --character "$S/$1/Players/a2.plr" "${@:3}" > "$L/$n.log" 2>&1 || echo "$n ended with $?"; }
  window() { local n=$1 s=$2 port=$3; shift 3; env TRS_CAPTURE_SLOT="tuned-$n" TRS_CAPTURE_PORT=$port TRS_FPS_CAP=60 "$@" timeout 400 "$M/tools/capture-port.sh" "$s" "$L/$n" > "$L/$n.out" 2>&1 || echo "$n ended with $?"; }
  # Two at a time: quiet and busy worlds, then the window, then a new world from the menu.
  host quiet . Kingdom_of_Hoodlums.wld --ticks 3000 & host busy . The_Dope_Base.wld --ticks 2000 --crowd 100,100 & wait
  window surface surface 27251 & window cave cave 27252 & wait
  SLOT=tuned-new PORT=27253 "$M/tools/new-world-check.sh" "$M/tools/capture/newworld.script" "$L/new" > "$L/new.out" 2>&1 || echo "the new world ended with $?" &
  window items arena 27254 SCRIPT_OVERRIDE="$M/tools/capture/items.script" & wait
  if [ -n "${TUNE_MODS:-}" ]; then
    mkdir -p "$S/Mods" "$S/Modded"; cp -a "$TUNE_MODS/." "$S/Mods/"; cp -a "$S/Players" "$S/Worlds" "$S/Modded/"
    host mods Modded The_Dope_Base.wld --ticks 1500 --crowd 100,100 & window modded surface 27255 TRS_CAPTURE_MODS="$TUNE_MODS" & wait
  fi
  m=$(find "$P/raw" -name '*.profraw' -size +0 | wc -l); echo "$m programs wrote what they counted"; [ "$m" -ge 8 ] || exit 1
  llvm-profdata merge -o "$P/all.profdata" "$P/raw"
  ls -l "$P/raw" > "$L/counted.txt"; rm -rf "$P/raw" "$S" "$HOME"/.cache/ref-sandbox-slots/tuned-*
}
use() { build use "-Cprofile-use=$P/all.profdata"; ls -l "$P/use/$T/release"/{terraria-rs,trs_client,trs_host,trs_server}; }
for part in ${1:-gen record use}; do case $part in gen|record|use) echo "$part"; $part ;; *) sed -n 2,10p "$0"; exit 2 ;; esac; done
