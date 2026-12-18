#!/usr/bin/env bash
# Regenerates rust/crates/trs_lang/src/map_legend.tsv: the map legend names (`Lang.GetMapObjectName` per tile and option, the
# station names of the recipe requirement line and the legend of the map) as the game's own runtime builds them (plan 72,
# 10a.6 follow-up item 4). The lang probe (csharp/spike/headless/LangProbe.cs) writes maplegend.tsv in a scratch copy of the
# staged runtime; this script copies it into the crate. Gitignored: derived from the game, never committed (like the culture
# table, tools/gen-culture-collation.sh). Scratch dir only; the real saves and ~/.local/share/Terraria are not touched (HOME is a
# scratch folder for the run).
set -euo pipefail
export DOTNET_ROOT="$HOME/.dotnet"
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
R="$MIG_ROOT/runtime"
"$MIG_ROOT/tools/build-lang-probe.sh" > /dev/null
S="$(mktemp -d)"
trap 'rm -rf "$S"' EXIT
cp -a "$R/." "$S/"
cp "$MIG_ROOT/reports/lang-probe/Terraria.exe" "$S/Terraria.exe"
cp "$MIG_ROOT/reports/lang-probe/Terraria.pdb" "$S/" 2>/dev/null || true
mkdir -p "$S/home" "$S/save" "$S/lang-out" "$S/xdg/data" "$S/xdg/config" "$S/xdg/cache"
set +e
(cd "$S" && env -u DISPLAY -u WAYLAND_DISPLAY SDL_VIDEODRIVER=offscreen MONO_IOMAP=all LD_LIBRARY_PATH="$S/lib64" \
  HOME="$S/home" XDG_DATA_HOME="$S/xdg/data" XDG_CONFIG_HOME="$S/xdg/config" XDG_CACHE_HOME="$S/xdg/cache" \
  LANG_OUT="$S/lang-out" timeout 600 ./Terraria.bin.x86_64 Terraria.exe > "$S/run.out" 2>&1)
RC=$?
set -e
[ -s "$S/lang-out/maplegend.tsv" ] || { echo "no maplegend.tsv (probe exit $RC); tail of run.out:" >&2; tail -5 "$S/run.out" >&2; exit 4; }
DEST="$MIG_ROOT/rust/crates/trs_lang/src/map_legend.tsv"
cp "$S/lang-out/maplegend.tsv" "$DEST.new"
mv "$DEST.new" "$DEST"
echo "map legend: $DEST ($(wc -l < "$DEST") names)"
