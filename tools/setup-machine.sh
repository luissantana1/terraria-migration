#!/usr/bin/env bash
# Says what is missing on this computer, or puts the private archive of tools/pack-work.sh in its places (only for who has one; tools/from-steam.sh
# makes the same from Steam). Nothing that is already there is overwritten.
#   tools/setup-machine.sh port-private.tar.zst     run from a clone that lies in a folder of its own: FOLDER/terraria-migration
#   tools/setup-machine.sh --check                  only says what is missing
set -euo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"; P="$(dirname "$M")"; missing=0
say() { echo "missing: $1"; missing=1; }
add() { # FROM TO
  if [ -d "$1" ] && [ ! -L "$1" ]; then mkdir -p "$2"; (cd "$1" && find . -mindepth 1 -maxdepth 1 -print0) | while IFS= read -r -d '' n; do add "$1/$n" "$2/$n"; done
  elif [ -e "$2" ] || [ -L "$2" ]; then cmp -s "$1" "$2" 2>/dev/null || [ -L "$2" ] || echo "left as it is: $2"
  else cp -a "$1" "$2"; fi; }
[ $# -eq 1 ] || { sed -n 2,5p "$0"; exit 2; }
if [ "$1" != --check ]; then
  A="$(realpath "$1")"; [ ! -e "$A.sha256" ] || (cd "$(dirname "$A")" && sha256sum --quiet -c "$(basename "$A").sha256")
  W="$(mktemp -d "$P/setup.XXXXXX")"; trap 'rm -rf "$W"' EXIT; tar --zstd -xf "$A" -C "$W"; D="$W/port-private"
  echo "putting the private files in their places (less than a minute)"
  add "$D/outer" "$P"; add "$D/inner" "$M"; add "$D/home/lang" "${TRS_DATA:-$HOME/.local/share/terraria-rs}/lang"
  for n in ref-sandbox-1 trs-appimage trs-windows; do [ ! -e "$D/home/cache/$n" ] || add "$D/home/cache/$n" "$HOME/.cache/$n"; done
  [ ! -d "$D/home/memory" ] || add "$D/home/memory" "$HOME/.claude/projects/$(printf %s "$P" | tr -c 'A-Za-z0-9' -)/memory"
  if [ -s "$D/uncommitted.patch" ]; then cp "$D/uncommitted.patch" "$P/uncommitted.patch"; echo "changes that were not committed on the other computer: $P/uncommitted.patch (git apply it if you want them)"; fi
  # The original's own files come from the Terraria of this computer.
  S="${TERRARIA:-$HOME/.local/share/Steam/steamapps/common/Terraria}"
  for r in "$M/runtime" "$P/terraria-reference/runtime"; do [ -d "$r" ] && for n in Content lib64; do ln -sfn "$S/$n" "$r/$n"; done; done
  # The mod translator reads the names of tModLoader from its own folder.
  T="${TML:-$HOME/.local/share/Steam/steamapps/common/tModLoader}"; R="$P/mod-translator/refs"
  [ ! -d "$P/mod-translator" ] || [ -e "$R" ] || [ ! -f "$T/tModLoader.dll" ] || ln -sfn "$T" "$R"
fi
for f in pristine/Terraria.csproj build-pristine/refs.rsp runtime/FNA.dll rust/crates/trs_lang/src/map_legend.tsv rust/crates/trs_ui/src/bestiary_entries.tsv rust/crates/trs_ui/src/culture_collation.bin; do [ -e "$M/$f" ] || say "$f: tools/from-steam.sh"; done
[ -e "$P/terraria-reference/work" ] || say "../terraria-reference: tools/from-steam.sh"
[ -d "$M/runtime/Content/Images" ] || say "Terraria: install it in Steam, or TERRARIA=its folder with this script"
[ -d "$HOME/.cache/ref-sandbox-1/Worlds" ] || say "the test saves: tools/make-sandbox.sh, after the build"
[ -e "${TRS_DATA:-$HOME/.local/share/terraria-rs}/lang/en-US/idfields.tsv" ] || say "idfields.tsv: tools/from-steam.sh"
[ -d "$P/mod-translator" ] || say "../mod-translator: gh repo clone luissantana1/terraria-mod-translator $P/mod-translator"
[ -f "$P/mod-translator/refs/tModLoader.dll" ] || say "mod-translator/refs, a link to tModLoader's folder (install it in Steam, then: ln -s FOLDER $P/mod-translator/refs)"
for p in git cargo cc zstd python3 rsync ffmpeg systemd-run; do command -v $p > /dev/null || say "the program $p"; done
[[ "$(ldconfig -p)" == *libSDL3.so* ]] || say "SDL3"
[[ "$(rustup target list --installed 2>/dev/null)" == *wasm32-unknown-unknown* ]] || say "rustup target add wasm32-unknown-unknown (mods)"
ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll > /dev/null 2>&1 || say "the .NET 10 SDK in ~/.dotnet (both translators, the recorder)"
[ -d "$HOME/.dotnet/tools/.store/ilspycmd" ] || say "dotnet tool install -g ilspycmd (mod translator)"
[ $missing = 1 ] || echo "all there"
echo "The state here: $(git -C "$M" log -1 --format='%h %s')"; exit $missing
