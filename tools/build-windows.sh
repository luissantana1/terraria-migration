#!/usr/bin/env bash
# Plan 79: the game for Windows (x86_64), built on Linux: dist/Terraria-port-beta-windows-x86_64.zip. Nothing of Terraria's content goes in.
#   [NOBUILD=1] tools/build-windows.sh
# Needs mingw-w64-gcc, `rustup target add x86_64-pc-windows-gnu`, and in ~/.cache/trs-windows SDL's own SDL3-devel-*-mingw.tar.gz
# (github.com/libsdl-org/SDL) with SHA256SUMS, unpacked in `sdl/`. The tables of names and numbers: as for build-appimage.sh.
set -euo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"; C="$HOME/.cache/trs-windows"; T=x86_64-pc-windows-gnu; R="$M/rust/target/$T/release"
OUT="$M/dist/Terraria-port-beta-windows-x86_64.zip"; IDS="${TRS_DATA:-$HOME/.local/share/terraria-rs}/lang/en-US"
(cd "$C" && sha256sum --quiet -c SHA256SUMS)
SDL="$(echo "$C"/sdl/SDL3-*/x86_64-w64-mingw32)"
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-L native=$SDL/lib -C target-feature=+crt-static"
[ -n "${NOBUILD:-}" ] || (cd "$M/rust" && cargo build --release --offline --target $T -p trs_setup -p trs_client -p trs_game --bins --features trs_client/audio)
A="$(mktemp -d "$C/zip.XXXXXX")"; trap 'rm -rf "$A"' EXIT; D="$A/Terraria port"; mkdir -p "$D/data" "$M/dist"
for p in terraria-rs trs_client trs_host trs_server; do x86_64-w64-mingw32-strip -o "$D/$p.exe" "$R/$p.exe"; done
cp "$SDL/bin/SDL3.dll" "$D/"; cp "$SDL/share/licenses/SDL3/LICENSE.txt" "$D/data/SDL3-licence.txt"
cp "$IDS/idfields.tsv" "$IDS/netids.tsv" "$D/data/"
# Every library is Windows' own or lies in the folder.
for f in "$D"/*.exe; do x86_64-w64-mingw32-objdump -p "$f" | awk '/DLL Name/ { print $3 }'; done | sort -uf | while read -r l; do
  case "${l,,}" in sdl3.dll|kernel32.dll|ntdll.dll|user32.dll|advapi32.dll|bcrypt*.dll|ws2_32.dll|userenv.dll|msvcrt.dll|ucrtbase.dll|api-ms-win-*) ;;
    *) echo "not in the zip and perhaps not in Windows: $l" >&2; exit 1 ;; esac
done
rm -f "$OUT.new"; (cd "$A" && bsdtar --format zip -cf "$OUT.new" "Terraria port"); mv "$OUT.new" "$OUT"; ls -l "$OUT"
