#!/usr/bin/env bash
# Packs the game and the translator with all it needs (.NET's runtime, Rust's compiler, the port's mod API) into one zip for another Linux computer:
#   ./pack.sh        dist/Terraria-port-with-mod-translator-linux-x86_64.zip
# The AppImage is the last one of the port's tools/build-appimage.sh. No mods, nothing of Terraria's and nothing of tModLoader's goes in.
set -euo pipefail
H="$(cd "$(dirname "$0")" && pwd)"; PORT="$(realpath "${PORT:-$H/..}")"; N=Terraria-port-with-mod-translator; OUT="$H/dist/$N-linux-x86_64.zip"
"$H/build.sh"; mkdir -p "$H/work" "$H/dist"; D="$(mktemp -d "$H/work/pack.XXXXXX")"; trap 'rm -rf "$D"' EXIT; P="$D/$N"; T="$P/mod-translator"; mkdir -p "$T/bin/shape" "$T/tools/dotnet/shared/Microsoft.NETCore.App" "$P/rust/mods"
cp "$PORT/dist/Terraria-port-beta-x86_64.AppImage" "$P/"; (cd "$PORT" && git archive HEAD rust/mods/api) | tar -x -C "$P"
cp -r "$H"/{translate.sh,settle.py,made,README.md} "$T/"; mkdir -p "$T/rt"; cp -r "$H/rt/Cargo.toml" "$H/rt/src" "$T/rt/"; cp "$H"/bin/*.dll "$H/bin/tmod.runtimeconfig.json" "$T/bin/"; cp "$H/bin/shape/tModLoader.dll" "$T/bin/shape/"
# .NET: what runs programs, not what builds them.
V="$(ls "$HOME/.dotnet/shared/Microsoft.NETCore.App" | grep '^10\.' | sort -V | tail -1)"
cp "$HOME"/.dotnet/{dotnet,LICENSE.txt,ThirdPartyNotices.txt} "$T/tools/dotnet/"; cp -r "$HOME/.dotnet/shared/Microsoft.NETCore.App/$V" "$T/tools/dotnet/shared/Microsoft.NETCore.App/"
mkdir -p "$T/tools/dotnet/host/fxr"; cp -r "$HOME/.dotnet/host/fxr/$V" "$T/tools/dotnet/host/fxr/"
# Rust: the compiler, its linker, and the library for wasm32.
R="$(rustc --print sysroot)"; L=lib/rustlib; mkdir -p "$T/tools/rust/bin" "$T/tools/rust/$L/x86_64-unknown-linux-gnu"
cp "$R"/bin/{rustc,cargo} "$T/tools/rust/bin/"; cp -L "$R"/lib/*.so* "$T/tools/rust/lib/"; cp -r "$R/$L/x86_64-unknown-linux-gnu/bin" "$T/tools/rust/$L/x86_64-unknown-linux-gnu/"; cp -r "$R/$L/wasm32-unknown-unknown" "$T/tools/rust/$L/"
cp -r "$R/share/doc/rust" "$T/tools/rust/licences"; rm -rf "$T/tools/rust/licences/html"
cat > "$T/tools/ILSpy-LICENCE.txt" <<'L'
ICSharpCode.Decompiler.dll is part of ILSpy (github.com/icsharpcode/ILSpy), Copyright AlphaSierraPapa for the ILSpy team, MIT licence:
Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:
The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.
THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
L
cat > "$P/READ ME.txt" <<'L'
Terraria port with the mod translator, for Linux (x86_64)

1. Unpack all of it into a folder of yours and keep the folders together.
2. Start Terraria-port-beta-x86_64.AppImage. The first time it asks for your own copy of Terraria.
3. For mods of tModLoader: install tModLoader and the mods in Steam, start them once there if they do not show up here,
   then in the game: Mods, Manage Mods, Translate tModLoader Mods.

Needs: glibc 2.44 or newer (ldd --version), Vulkan, python3, and ffmpeg for the sounds of mods.
Calamity takes some minutes and about 3 GB of memory. A translated mod is its authors' work: keep it to yourself.
If the game does not start by a double click:  chmod +x Terraria-port-beta-x86_64.AppImage
L
rm -f "$OUT"; python3 - "$D" "$OUT" <<'Y'
import os,sys,zipfile
top,out=sys.argv[1:]
with zipfile.ZipFile(out+".new","w",zipfile.ZIP_DEFLATED,compresslevel=6) as z:
    for d,_,fs in sorted(os.walk(top)):
        for f in sorted(fs): p=os.path.join(d,f); z.write(p,os.path.relpath(p,top))
os.rename(out+".new",out)
Y
ls -l "$OUT"
