#!/usr/bin/env bash
# The whole way with our own test mods, one of things, one of code only and one that needs the first: C# -> .dll -> .tmod -> the translator -> mod.wasm -> the port's check without a window.
set -euo pipefail
export DOTNET_ROOT="$HOME/.dotnet" PATH="$HOME/.dotnet:$PATH"
H="$(cd "$(dirname "$0")/.." && pwd)"; "$H/build.sh"; W="$H/work/test"; rm -rf "${W:?}"; mkdir -p "$W/alone"
make() { # NAME [NEEDS]
  local N=$1 T="$H/test/$1"; mkdir -p "$W/$N"; cp -r "$T/files/." "$W/$N/"
  dotnet "$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | tail -1)" -noconfig -nostdlib -nologo -langversion:latest -target:library -optimize+ @"$H/bin/fx.rsp" "-r:$H/bin/shape/tModLoader.dll" ${2:+"-r:$W/${2%@*}/${2%@*}.dll"} "-out:$W/$N/$N.dll" "$T/$N.cs"
  dotnet "$H/bin/tmod.dll" pack "$W/$N" "$W/$N.tmod" "$N" 1.2 "$N" "The port" ${2:+"$2"}
}
make EmberTest; make CodeTest; make LandTest; make NeedTest EmberTest@1.1
export TRS_TML="${TRS_TML-}" TRS_TMODS=""
# What it needs is not there, or is too old: nothing is made.
cp "$W/NeedTest.tmod" "$W/alone/"; code=0; said="$("$H/translate.sh" "$W/alone/NeedTest.tmod" "$W/Mods")" || code=$?
[ $code = 4 ] && grep -qx "missing: EmberTest" <<< "$said" && [ ! -e "$W/Mods/need_test" ] || { echo "a missing mod was not noticed ($code): $said"; exit 1; }
dotnet "$H/bin/tmod.dll" pack "$W/EmberTest" "$W/alone/EmberTest.tmod" EmberTest 1.0 EmberTest "The port"; code=0; said="$("$H/translate.sh" "$W/alone/NeedTest.tmod" "$W/Mods")" || code=$?
[ $code = 4 ] && grep -qx "missing: EmberTest 1.1 or newer, 1.0 is there" <<< "$said" || { echo "an old mod was not noticed ($code): $said"; exit 1; }
# EmberTest comes with the one that needs it, and is not made twice.
"$H/translate.sh" "$W/NeedTest.tmod" "$W/Mods" | tee "$W/said"; grep -q "^needed: EmberTest" "$W/said"
"$H/translate.sh" "$W/NeedTest.tmod" "$W/Mods" > "$W/said"; ! grep "^needed: " "$W/said"
grep -qx 'needs = \["ember_test"\]' "$W/Mods/need_test/mod.toml"; grep -q '"ember_test:ember_shard", 7' "$W/Mods/need_test/recipes.toml"; grep -q 'ember_test:scorched' "$W/Mods/need_test/code/src/lib.rs"
grep -q "BetterBlade.*built on EmberBlade" "$W/Mods/need_test/report.md"; grep -q "HoldItem.*code of the mod EmberTest" "$W/Mods/need_test/report.md"
# One line of an AI that is not known costs that line and not the AI; FindFrame says which picture shows.
E="$W/Mods/ember_test"; grep -q "Cinderling.AI.*a part of it is left out.*guideItem" "$E/report.md"; [ "$(awk '/^fn /{on=/cinderling_ai/} on' "$E/code/src/lib.rs" | grep -c 'put_velocity\|shoot\|LOCAL\|AI0')" -ge 4 ]; grep -q "fn npc_cinderling_frame" "$E/code/src/lib.rs"; ! grep -q "frame_time" "$E/npcs.toml"
"$H/translate.sh" "$W/CodeTest.tmod" "$W/Mods"
# Of what LandTest is made of nothing is left out.
"$H/translate.sh" "$W/LandTest.tmod" "$W/Mods"; L="$W/Mods/land_test"; grep -q "^## Not taken over: 0" "$L/report.md"; [ "$(grep -o "/\* late \*/" "$L/code/src/lib.rs" | wc -l)" = 4 ]; [ -z "$(ls "$L/Images" | awk 'length($0) > 68')" ]; grep -q 'Pic("drawn_a_folder_with' "$L/code/src/lib.rs"; [ "$(cat "$L"/{biomes,mounts,equipment,npcs,shops,talks}.toml | grep -c '^\[\[')" = 15 ]
# FullTest needs the user's own tModLoader: what it uses is not in shape/.
if T="$(ls -d "${TML:-$HOME/.local/share/Steam/steamapps/common/tModLoader}" 2>/dev/null)" && [ -f "$T/tModLoader.dll" ]; then
  mkdir -p "$W/FullTest"; cp -r "$H/test/FullTest/files/." "$W/FullTest/"; F="$(ls -d "$HOME"/.dotnet/shared/Microsoft.NETCore.App/*/ | tail -1)"; R=()
  for d in "$F"/System*.dll "$F"/netstandard.dll "$F"/mscorlib.dll $(find "$T/Libraries" -name FNA.dll -o -name ReLogic.dll); do R+=("-r:$d"); done
  dotnet "$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | tail -1)" -noconfig -nostdlib -nologo -langversion:latest -target:library -optimize+ -nowarn:CS8632 "${R[@]}" "-r:$T/tModLoader.dll" "-out:$W/FullTest/FullTest.dll" "$H/test/FullTest/FullTest.cs"
  dotnet "$H/bin/tmod.dll" pack "$W/FullTest" "$W/FullTest.tmod" FullTest 1.0 FullTest "The port"; TRS_TML="$T" "$H/translate.sh" "$W/FullTest.tmod" "$W/Mods"
  # WindowTest is built on a library whose windows the translator has written itself: its whole program is run, and nothing of it is left out.
  mkdir -p "$W/SilkyUIFramework" "$W/WindowTest"; cp -r "$H/test/WindowTest/files/." "$W/WindowTest/"; L="$W/SilkyUIFramework/SilkyUIFramework.dll"
  own() { dotnet "$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | tail -1)" -noconfig -nostdlib -nologo -langversion:latest -target:library -optimize+ -nowarn:CS8632,CS1701,CS1702 "${R[@]}" "-r:$T/tModLoader.dll" "$@"; }
  own "-out:$L" "$H/test/WindowTest/library/SilkyUIFramework.cs"; own "-r:$L" "-out:$W/WindowTest/WindowTest.dll" "$H/test/WindowTest/WindowTest.cs"
  dotnet "$H/bin/tmod.dll" pack "$W/SilkyUIFramework" "$W/SilkyUIFramework.tmod" SilkyUIFramework 1.0 SilkyUIFramework "The port"; dotnet "$H/bin/tmod.dll" pack "$W/WindowTest" "$W/WindowTest.tmod" WindowTest 1.0 WindowTest "The port" SilkyUIFramework
  TRS_TML="$T" "$H/translate.sh" "$W/WindowTest.tmod" "$W/Mods"; grep -q "^## Not taken over: 0" "$W/Mods/window_test/report.md"
  # PartsTest has windows made of Terraria's own parts and nothing in the world: it is run whole too, without any library.
  mkdir -p "$W/PartsTest"; cp -r "$H/test/PartsTest/files/." "$W/PartsTest/"; own "-out:$W/PartsTest/PartsTest.dll" "$H/test/PartsTest/PartsTest.cs"; dotnet "$H/bin/tmod.dll" pack "$W/PartsTest" "$W/PartsTest.tmod" PartsTest 1.0 PartsTest "The port"
  TRS_TML="$T" "$H/translate.sh" "$W/PartsTest.tmod" "$W/Mods"; grep -q "^## Not taken over: 0" "$W/Mods/parts_test/report.md"; [ -f "$W/Mods/parts_test/code/src/program.bin" ]
  # TableTest has a tile that keeps an item and windows drawn by its own code: translated piece by piece, and nothing of it is left out.
  mkdir -p "$W/TableTest"; cp -r "$H/test/TableTest/files/." "$W/TableTest/"; own -nowarn:CS0649 "-out:$W/TableTest/TableTest.dll" "$H/test/TableTest/TableTest.cs"; dotnet "$H/bin/tmod.dll" pack "$W/TableTest" "$W/TableTest.tmod" TableTest 1.0 TableTest "The port"
  TRS_TML="$T" "$H/translate.sh" "$W/TableTest.tmod" "$W/Mods"; grep -q "^## Not taken over: 0" "$W/Mods/table_test/report.md"
  echo "What TableTest does in the game: TRS_TABLE=$W/Mods/table_test cargo test -p trs_game --features wasm --test mods_table"
  echo "What WindowTest and PartsTest do in the game: TRS_WINDOW=$W/Mods/window_test TRS_PARTS=$W/Mods/parts_test cargo test -p trs_game --features wasm --test mods_window"
  echo "What FullTest does in the game: TRS_FULL=$W/full cargo test -p trs_game --features wasm --test mods_full"
fi
# One step of FullTest's world goes wrong on purpose, to show that it costs only itself: that one mistake is looked for, by itself.
C="${PORT:-$H/..}/tools/check-mods.sh"
if [ -d "$W/Mods/full_test" ]; then
  mkdir -p "$W/full"; rm -rf "$W/full/full_test"; mv "$W/Mods/full_test" "$W/full/"; said="$("$C" "$W/full")" || true
  [ "$(grep -c MISTAKE <<< "$said")" = 1 ] && grep -q "MISTAKE.*world_step" <<< "$said" || { echo "$said"; echo "FullTest's code does not do what it should"; exit 1; }
fi
"$C" "$W/Mods"
echo "What LandTest does in the game: TRS_LAND=$W/Mods cargo test -p trs_game --features wasm --test mods_land (in the port's rust/)"
