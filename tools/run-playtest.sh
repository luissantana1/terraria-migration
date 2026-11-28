#!/usr/bin/env bash
# Interactive client play test of the Rust projectile port.
#
#   tools/run-playtest.sh [projectile|rust]
#
# Builds the Rust library and the patched client, installs the client into runtime/, and starts it on a DISPOSABLE copy
# of the saves with the native projectile path live (PROJECTILE_LIVE=1, or RUST_LIVE=1 with `rust`). Play normally;
# when you quit, the log is summarized. Saves: by default a copy of the sandbox (~/.cache/ref-sandbox-1, character a2,
# world Kingdom_of_Hoodlums). PLAYTEST_SAVES=real copies your own ~/.local/share/Terraria instead. Either way the
# originals are never written; their hashes are checked before and after.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
MODE="${1:-projectile}"
STAMP="$(date +%Y%m%d-%H%M%S)"
OUT="$ROOT/reports/playtest-$STAMP"
CACHE="$HOME/.cache/terraria-playtest/$STAMP"
REAL="$HOME/.local/share/Terraria"
SOURCE="$HOME/.cache/ref-sandbox-1"
[ "${PLAYTEST_SAVES:-sandbox}" = real ] && SOURCE="$REAL"
mkdir -p "$OUT" "$CACHE"

if pgrep -f 'Terraria\.bin\.x86_64' >/dev/null; then echo "Terraria is already running; close it first." >&2; exit 2; fi
hash_tree(){ if [ -d "$1" ]; then (cd "$1" && find Players Worlds -type f -print0 2>/dev/null | sort -z | xargs -0 -r sha256sum); fi; }
hash_tree "$SOURCE" > "$OUT/source-before.sha256"; hash_tree "$REAL" > "$OUT/real-before.sha256"

echo "[playtest] building (Rust release, client)..."
(cd "$ROOT/rust" && cargo build --release) > "$OUT/rust-build.log" 2>&1 || { echo "Rust build failed: $OUT/rust-build.log" >&2; exit 1; }
"$ROOT/tools/build-host.sh" > "$OUT/client-build.log" 2>&1 || { echo "client build failed: $OUT/client-build.log" >&2; exit 1; }
cp "$ROOT/build-host/Terraria.exe" "$ROOT/runtime/Terraria.exe"
cp -a "$SOURCE/." "$CACHE/"

LIVE=PROJECTILE_LIVE; [ "$MODE" = rust ] && LIVE=RUST_LIVE
echo "[playtest] starting the client ($LIVE=1); saves: $CACHE"
(cd "$ROOT/runtime" && env "$LIVE=1" ./Terraria -savedirectory "$CACHE") > "$OUT/client.log" 2>&1
echo "$?" > "$OUT/exit-code.txt"

hash_tree "$SOURCE" > "$OUT/source-after.sha256"; hash_tree "$REAL" > "$OUT/real-after.sha256"
SAVES=unchanged; cmp -s "$OUT/source-before.sha256" "$OUT/source-after.sha256" && cmp -s "$OUT/real-before.sha256" "$OUT/real-after.sha256" || SAVES=CHANGED
{
  echo "# Play test $STAMP ($LIVE=1)"
  echo "- exit code: $(cat "$OUT/exit-code.txt")"
  echo "- original saves: $SAVES (the test used the copy in $CACHE)"
  echo "- native failures (ABI-2x failed / context AI failed / damage failed): $(grep -ac 'failed style\|ABI-2[0-9] [a-z ]*failed\|damage failed\|context AI failed' "$OUT/client.log")"
  NOISE='gpath.c:115|not supported: System.DllNotFoundException'
  echo "- exceptions (excluding the known RGB-keyboard SDK probes): $(grep -a 'Exception' "$OUT/client.log" | grep -Evc "$NOISE")"
  echo "- MISMATCH lines: $(grep -ac 'MISMATCH' "$OUT/client.log")"
  echo "- client crash: $(grep -ac 'crash' "$OUT/client.log")"
  echo; echo "First error lines (known harmless GTK/RGB-SDK lines hidden):"; grep -a 'Exception\|failed\|MISMATCH\|crash' "$OUT/client.log" | grep -Ev "$NOISE" | head -20 | cut -c1-300
} > "$OUT/SUMMARY.md"
cat "$OUT/SUMMARY.md"
