#!/usr/bin/env bash
# Builds the translator (bin/tmod.dll), offline: the SDK's own compiler and the decompiler library of `ilspycmd`. Nothing is done when it is up to date.
set -euo pipefail
export DOTNET_ROOT="$HOME/.dotnet" PATH="$HOME/.dotnet:$PATH"
H="$(cd "$(dirname "$0")" && pwd)"; mkdir -p "$H/bin"
CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | tail -1)"; R="$(dirname "$CSC")"
I="$(dirname "$(find "$HOME/.dotnet/tools/.store/ilspycmd" -name ICSharpCode.Decompiler.dll | sort | tail -1)")"
[ -f "$I/ICSharpCode.Decompiler.dll" ] || { echo "ilspycmd is missing: dotnet tool install -g ilspycmd"; exit 2; }
FX="$(ls -d "$HOME"/.dotnet/shared/Microsoft.NETCore.App/10.* | sort -V | tail -1)"
fx() { for f in "$FX"/*.dll; do echo "-r:$f"; done; }
newer() { [ ! -e "$1" ] || [ -n "$(find "${@:2}" -newer "$1" -print -quit)" ]; }
csc() { dotnet "$CSC" -noconfig -nostdlib -nologo -langversion:latest -nullable- -nowarn:CS0649,CS0169,CS0660,CS0661,CS0108,CS8632 "$@"; }
if newer "$H/bin/shape/tModLoader.dll" "$H/shape"; then
  mkdir -p "$H/bin/shape"; fx > "$H/bin/fx.rsp"
  csc @"$H/bin/fx.rsp" -target:library "-out:$H/bin/shape/tModLoader.dll" "$H"/shape/*.cs
fi
if newer "$H/bin/tmod.dll" "$H/src"; then
  fx > "$H/bin/fx.rsp"
  csc @"$H/bin/fx.rsp" -target:exe "-out:$H/bin/tmod.dll" "-r:$R/Microsoft.CodeAnalysis.dll" "-r:$R/Microsoft.CodeAnalysis.CSharp.dll" "-r:$I/ICSharpCode.Decompiler.dll" "$H"/src/*.cs
  cp "$R/Microsoft.CodeAnalysis.dll" "$R/Microsoft.CodeAnalysis.CSharp.dll" "$I/ICSharpCode.Decompiler.dll" "$H/bin/"
  for f in System.Reflection.Metadata System.Collections.Immutable; do [ -e "$FX/$f.dll" ] || cp "$I/$f.dll" "$H/bin/"; done
  echo '{ "runtimeOptions": { "tfm": "net10.0", "framework": { "name": "Microsoft.NETCore.App", "version": "10.0.0" } } }' > "$H/bin/tmod.runtimeconfig.json"
fi
# Our own writing of what a mod's whole program asks for (`kit/`).
if newer "$H/bin/kit.dll" "$H/kit"; then
  [ -f "$H/bin/fx.rsp" ] || fx > "$H/bin/fx.rsp"
  csc -nowarn:CS0626,CS8509,CS1718,CS0067,CS0414 @"$H/bin/fx.rsp" -target:library -unsafe "-out:$H/bin/kit.dll" "$H"/kit/*.cs
fi
