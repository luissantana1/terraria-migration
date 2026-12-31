#!/usr/bin/env bash
# Plan 78: packs the game into one file, dist/Terraria-port-beta-x86_64.AppImage. Nothing of Terraria's content goes in: the game asks the player for it.
#   [NOBUILD=1] tools/build-appimage.sh
#   TUNED=1 [TUNE_MODS=FOLDER] tools/build-appimage.sh    with the programs of tools/build-tuned.sh (some 20 minutes, a tenth faster); with NOBUILD=1 those that are there
# Needs ~/.cache/trs-appimage with `appimagetool` and `runtime` (github.com/AppImage: appimagetool and type2-runtime, x86_64) and their SHA256SUMS,
# the system's SDL3, and the tables of names and numbers of tools/gen-lang-data.sh (idfields.tsv, netids.tsv).
set -euo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"; C="$HOME/.cache/trs-appimage"; R="$M/rust/target/release"; OUT="$M/dist/Terraria-port-beta-x86_64.AppImage"
IDS="${TRS_DATA:-$HOME/.local/share/terraria-rs}/lang/en-US"
# One at a time: two of them would write the same file.
exec 8> "$C/lock"; flock -n 8 || { echo "another build is running: waiting for it"; flock 8; }
(cd "$C" && sha256sum --quiet -c SHA256SUMS)
if [ -n "${TUNED:-}" ]; then R="$HOME/.cache/trs-pgo/use/x86_64-unknown-linux-gnu/release"; [ -n "${NOBUILD:-}" ] || "$M/tools/build-tuned.sh"; NOBUILD=1; fi
[ -n "${NOBUILD:-}" ] || (cd "$M/rust" && cargo build --release --offline -p trs_setup -p trs_client -p trs_game --bins --features trs_client/audio)
A="$(mktemp -d "$C/AppDir.XXXXXX")"; NEW="$OUT.new.$$"; trap 'rm -rf "$A" "$NEW"' EXIT; chmod 755 "$A"
mkdir -p "$A"/usr/{bin,lib,share/terraria-rs} "$M/dist"
for p in terraria-rs trs_client trs_host trs_server; do strip -o "$A/usr/bin/$p" "$R/$p"; chmod 755 "$A/usr/bin/$p"; done
cp -L "$(ldconfig -p | awk '/libSDL3\.so\.0.*x86-64/ { print $NF; exit }')" "$A/usr/lib/libSDL3.so.0"
cp "$IDS/idfields.tsv" "$IDS/netids.tsv" "$A/usr/share/terraria-rs/"
[ ! -d /usr/share/licenses/sdl3 ] || cp -r /usr/share/licenses/sdl3 "$A/usr/share/terraria-rs/sdl3-licence"
cp "$M/packaging/terraria-rs.desktop" "$M/packaging/terraria-rs.png" "$A/"
ln -s usr/bin/terraria-rs "$A/AppRun"; ln -s terraria-rs.png "$A/.DirIcon"
ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$C/appimagetool" --no-appstream --runtime-file "$C/runtime" "$A" "$NEW"
chmod 755 "$NEW"; mv "$NEW" "$OUT"; ls -l "$OUT"
