#!/usr/bin/env bash
# Makes everything of the original that the work needs and the repository may not hold, from the owner's own Terraria 1.4.5.8 of Steam:
# ../terraria-reference (its programs, the decompiled code), pristine/, runtime/, build-pristine/, and the tables the Rust code takes in. About 3 minutes.
#   tools/from-steam.sh [FOLDER]     FOLDER: the game's files (default: what Steam's download_depot wrote, then the installed game)
# Steam installs a newer version now. The right one, with the account that owns the game (840 MB, does not touch the installed game):
#   open  steam://open/console  and type   download_depot 105600 105602 4206021387845829879
# Needs the .NET 10 SDK in ~/.dotnet, python3, rsync; and once the network, for ilspycmd 11.1.0.9782 (another version writes other code).
# What is there already is left as it is: remove pristine/ (or a table) to have it made again. NOTHING it makes may be committed or uploaded.
set -euo pipefail
export DOTNET_ROOT="$HOME/.dotnet" DOTNET_CLI_TELEMETRY_OPTOUT=1; export PATH="$HOME/.dotnet:$PATH"
M="$(cd "$(dirname "$0")/.." && pwd)"; P="$(dirname "$M")"; R="$P/terraria-reference"; O="$M/reference/original"; V=11.1.0.9782
steam="$HOME/.local/share/Steam/steamapps"; installed="${TERRARIA:-$steam/common/Terraria}"
die() { echo "$1" >&2; exit 1; }
for p in dotnet python3 rsync; do command -v $p > /dev/null || die "missing program: $p"; done
fits() { [ -f "$1/Terraria.exe" ] && (cd "$1" && sha256sum --quiet --status -c "$O/steam-1.4.5.8.sha256" 2> /dev/null); }

F=""
if [ $# -ge 1 ]; then F="$(realpath "$1")"; fits "$F" || { (cd "$F" && sha256sum --quiet -c "$O/steam-1.4.5.8.sha256" 2>&1 | head -5); die "$F is not Terraria 1.4.5.8 for Linux (see the first lines of this script)"; }
elif [ -d "$R/work/embedded" ]; then F="$R/work"
else
  for d in "$steam/content/app_105600/depot_105602" "$HOME/.steam/steam/steamapps/content/app_105600/depot_105602" "$HOME/.local/share/Steam/ubuntu12_32/steamapps/content/app_105600/depot_105602" "$installed"; do
    if fits "$d"; then F="$d"; break; fi; done
  [ -n "$F" ] || die "No Terraria 1.4.5.8 found. In Steam's console (steam://open/console):
  download_depot 105600 105602 4206021387845829879
then run this again; it says where the files are if it cannot find them: tools/from-steam.sh THAT-FOLDER"
fi
echo "Terraria 1.4.5.8: $F"

mkdir -p "$R/work"
if [ ! -e "$R/work/Terraria.exe" ]; then cp "$F"/*.dll "$F/Terraria.exe" "$F/TerrariaServer.exe" "$R/work/"; rm -f "$R/work/OpenNAT.dll"; fi
if [ ! -e "$M/runtime/Terraria.bin.x86_64" ]; then
  [ "$F" != "$R/work" ] || die "runtime/ is missing: give the folder of the game's files"
  mkdir -p "$M/runtime"; (cd "$F" && cp $(awk '{ print $2 }' "$O/steam-1.4.5.8.sha256") "$M/runtime/")
  # Pictures and libraries stay where they are.
  L="$installed"; [ -d "$L/Content/Images" ] || L="$F"
  for n in Content lib64; do ln -sfn "$L/$n" "$M/runtime/$n"; done
fi

if [ ! -e "$M/pristine/Terraria.csproj" ]; then
  I="$HOME/.dotnet/tools/ilspycmd"; if ! "$I" --version 2> /dev/null | grep "$V" > /dev/null; then
    I="$R/ilspy/ilspycmd"; [ -x "$I" ] || dotnet tool install ilspycmd --version $V --tool-path "$R/ilspy" > /dev/null; fi
  echo "decompiling (half a minute to some minutes)"
  T="$(mktemp -d "$P/from-steam.XXXXXX")"; trap 'rm -rf "$T"' EXIT; mkdir -p "$R/reports"
  "$I" --disable-updatecheck -p --nested-directories -o "$T/raw" -r "$R/work" "$R/work/Terraria.exe" > "$R/reports/decompile.log" 2>&1 || { tail -5 "$R/reports/decompile.log" >&2; exit 1; }
  [ -e "$R/decompiled-pristine" ] || cp -a "$T/raw" "$R/decompiled-pristine"   # as the decompiler wrote it; some table tools read it
  python3 -I "$M/tools/decompile-fixes.py" "$T/raw"
  (cd "$T/raw" && sha256sum --quiet -c "$O/pristine.sha256") || die "the decompiled code is not the one the port was made from (above)"
  rm -rf "$M/pristine"; mv "$T/raw" "$M/pristine"; echo "pristine/: $(wc -l < "$O/pristine.sha256") files, all as they should be"
fi
[ -e "$R/decompiled" ] || ln -s decompiled-pristine "$R/decompiled"
if [ ! -e "$R/work/embedded" ]; then mkdir -p "$R/work/embedded"; cp "$M"/pristine/Terraria.Libraries.*.dll "$R/work/embedded/"; fi

if [ ! -e "$M/build-pristine/refs.rsp" ] || [ ! -e "$M/build-pristine/Terraria.exe" ]; then echo "compiling it again, as the check and for the translator"; "$M/tools/build-pristine.sh"; fi
C="$M/rust/crates"; D="${TRS_DATA:-$HOME/.local/share/terraria-rs}/lang/en-US"
[ -e "$C/trs_ui/src/culture_collation.bin" ] || "$M/tools/gen-culture-collation.sh"
[ -e "$C/trs_lang/src/map_legend.tsv" ] || "$M/tools/gen-map-legend.sh"
[ -e "$C/trs_ui/src/bestiary_entries.tsv" ] || "$M/tools/gen-bestiary-entries.sh"
[ -e "$D/idfields.tsv" ] && [ -e "$D/netids.tsv" ] || "$M/tools/gen-lang-data.sh"
(cd / && sed "s#LANG#$D#; s#CRATES#$C#" "$O/tables.sha256" | sha256sum --quiet -c) || echo "some tables differ from those of the first computer (above): look at that before trusting the checks" >&2
# The mod translator reads the names of tModLoader from its own folder.
L="${TML:-$steam/common/tModLoader}"; [ ! -d "$P/mod-translator" ] || [ -e "$P/mod-translator/refs" ] || [ ! -f "$L/tModLoader.dll" ] || ln -sfn "$L" "$P/mod-translator/refs"
echo "Done. Next: tools/setup-machine.sh --check"
