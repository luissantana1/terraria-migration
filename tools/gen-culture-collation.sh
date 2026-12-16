#!/usr/bin/env bash
# Regenerates rust/crates/trs_ui/src/culture_collation.bin: the collation tables of the game's own Mono runtime
# (runtime/mscorlib.dll, MonoKickstart) that `string.CompareTo` uses (plan 70, 8g decisions status). Scratch dir only.
set -euo pipefail
export DOTNET_ROOT="$HOME/.dotnet"
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
R="$MIG_ROOT/runtime"
CSC="$(ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll | head -1)"
S="$(mktemp -d)"
trap 'rm -rf "$S"' EXIT
"$HOME/.dotnet/dotnet" "$CSC" -nologo -nostdlib+ -r:"$R/mscorlib.dll" -r:"$R/System.dll" -r:"$R/System.Core.dll" \
  -out:"$S/dump.exe" "$MIG_ROOT/tools/culture-collation/CollationDump.cs"
for f in mscorlib.dll System.dll System.Core.dll I18N.dll I18N.West.dll Mono.Security.dll System.Configuration.dll System.Xml.dll monoconfig monomachineconfig; do
  cp "$R/$f" "$S/"
done
cp "$R/Terraria.bin.x86_64" "$S/dump.bin.x86_64"
ln -s "$R/lib64" "$S/lib64"
(cd "$S" && MONO_IOMAP=all timeout 120 ./dump.bin.x86_64)
python3 "$MIG_ROOT/tools/gen-culture-collation.py" "$S/dump.txt" "$S/long.txt" "$MIG_ROOT/rust/crates/trs_ui/src/culture_collation.bin"
