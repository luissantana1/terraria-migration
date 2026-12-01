#!/usr/bin/env bash
# Automated client play test of the projectile port (plans/55, "Automated play test").
#
#   tools/run-projectile-playtest-auto.sh [world]      (default world: Kingdom_of_Hoodlums)
#
# Builds the Rust library (release) and the patched client, installs the client into runtime/, copies the sandbox saves
# (~/.cache/ref-sandbox-1) to a disposable directory, and runs the client with PROJECTILE_LIVE=1 and PROJECTILE_PLAYTEST=1
# (csharp/client/PortDiag/ProjectilePlaytest.cs): seven scripted scenarios with the local player, screenshots, counters.
# Output: reports/playtest-auto-<stamp>/ (REPORT.md, demo-result.txt, phases.txt, client.log, *.png). The canonical saves
# (~/.cache/ref-sandbox-1 and ~/.local/share/Terraria) are hashed before and after and must be unchanged.
# PLAYTEST_SKIP_BUILD=1 skips the builds (uses the installed runtime/Terraria.exe); PLAYTEST_TIMEOUT (seconds, default 900).
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SOURCE="$HOME/.cache/ref-sandbox-1"
REAL="$HOME/.local/share/Terraria"
WORLD="${1:-Kingdom_of_Hoodlums}"; WORLD="${WORLD%.wld}"
STAMP="$(date +%Y%m%d-%H%M%S)"
OUT="$ROOT/reports/playtest-auto-$STAMP"
CACHE="$HOME/.cache/terraria-playtest-auto/$STAMP"
STATUS=0
mkdir -p "$OUT" "$CACHE"

hash_tree(){ if [ -d "$1" ]; then (cd "$1" && find . -type f -print0 | sort -z | xargs -0 -r sha256sum); fi; }
hash_tree "$SOURCE" > "$OUT/source-before.sha256"; hash_tree "$REAL" > "$OUT/real-before.sha256"

if pgrep -f '(^|/)Terraria\.bin\.x86_64( |$)' >/dev/null; then echo "Terraria is already running; close it first." | tee "$OUT/guard-failure.txt" >&2; exit 2; fi

BUILD="skipped"
if [ "${PLAYTEST_SKIP_BUILD:-0}" != 1 ]; then
  echo "[playtest-auto] building (Rust release, client)..."
  (cd "$ROOT/rust" && cargo build --release) > "$OUT/rust-build.log" 2>&1 || { echo "Rust build failed: $OUT/rust-build.log" >&2; exit 1; }
  "$ROOT/tools/build-host.sh" > "$OUT/client-build.log" 2>&1 || { echo "client build failed: $OUT/client-build.log" >&2; exit 1; }
  grep -q 'errors=0' "$OUT/client-build.log" || { echo "client build reported errors: $OUT/client-build.log" >&2; exit 1; }
  cp "$ROOT/build-host/Terraria.exe" "$ROOT/runtime/Terraria.exe"
  BUILD="$(grep -o 'csc exit=.*' "$OUT/client-build.log" | head -1)"
fi

cp -a "$SOURCE/." "$CACHE/"
# The sandbox world lost almost all its liquid in early November (0 water, 20 lava) and stays that way because
# oracle/mybase.txt depends on it. Play tests use the real save's copy of the world instead (read only), so oceans,
# lakes and lava layers exist. PLAYTEST_DRY_WORLD=1 keeps the sandbox world.
WORLD_SOURCE="sandbox (dry)"
if [ "${PLAYTEST_DRY_WORLD:-0}" != 1 ] && [ -f "$REAL/Worlds/$WORLD.wld" ]; then
  cp "$REAL/Worlds/$WORLD.wld" "$CACHE/Worlds/$WORLD.wld" && WORLD_SOURCE="real save (with liquid)"
fi
WORLD_MD5="$(md5sum "$CACHE/Worlds/$WORLD.wld" 2>/dev/null | cut -c1-8)"
# The disposable copy runs windowed at 1280x720 (the sandbox config is fullscreen 1920x1080).
if [ -f "$CACHE/config.json" ]; then
  sed -i -e 's/"Fullscreen": true/"Fullscreen": false/' -e 's/"DisplayWidth": [0-9]*/"DisplayWidth": 1280/' -e 's/"DisplayHeight": [0-9]*/"DisplayHeight": 720/' \
    -e 's/"DisplayWidth_Windowed": [0-9]*/"DisplayWidth_Windowed": 1280/' -e 's/"DisplayHeight_Windowed": [0-9]*/"DisplayHeight_Windowed": 720/' "$CACHE/config.json"
fi
WORLD_PATH="$CACHE/Worlds/$WORLD.wld"
[ -f "$WORLD_PATH" ] || { echo "missing world: $WORLD_PATH" | tee "$OUT/launch-error.txt" >&2; exit 2; }

echo "[playtest-auto] running the client (PROJECTILE_LIVE=1, PROJECTILE_PLAYTEST=1); saves: $CACHE"
START=$(date +%s)
(cd "$ROOT/runtime" && timeout --signal=TERM --kill-after=20 "${PLAYTEST_TIMEOUT:-900}s" env PROJECTILE_LIVE=1 PROJECTILE_PLAYTEST=1 PROJECTILE_PLAYTEST_OUT="$OUT" PROJECTILE_MISMATCH_ALL=1 \
  ORACLE_HASH="$OUT/oracle.txt" ORACLE_WORLD="$WORLD_PATH" ORACLE_NOPAUSE=1 ./Terraria -savedirectory "$CACHE") > "$OUT/client.log" 2>&1
RC=$?; echo "$RC" > "$OUT/exit-code.txt"; WALL=$(( $(date +%s) - START ))
rm -f "$OUT/oracle.txt"

hash_tree "$SOURCE" > "$OUT/source-after.sha256"; hash_tree "$REAL" > "$OUT/real-after.sha256"
SAVES=unchanged
cmp -s "$OUT/source-before.sha256" "$OUT/source-after.sha256" && cmp -s "$OUT/real-before.sha256" "$OUT/real-after.sha256" || { SAVES=CHANGED; STATUS=1; }

RESULT_FILE="$OUT/demo-result.txt"
[ -f "$RESULT_FILE" ] && grep -q '^status=PASS$' "$RESULT_FILE" || STATUS=1
NOISE='gpath.c:115|not supported: System.DllNotFoundException|DllNotFoundException'
EXC=$(grep -a 'Exception' "$OUT/client.log" | grep -Evc "$NOISE")
NATIVE_FAIL=$(grep -ac 'failed style\|ABI-2[0-9] [a-z ]*failed\|damage failed\|context AI failed' "$OUT/client.log")
# Known MISMATCH lines (not gameplay): the SetDefaults minionPos byte (recordByte 163, also in the server censuses) and the
# style-20-drill lab case, which in a client runs with the real local player as owner and differs by one velocity-jitter draw
# after the release Kill (plans/55, "Automated play test").
KNOWN_MISMATCH='SetDefaults type=[0-9]* draw=-1 status=0 recordByte=163 |AI context style-20-drill .*recordByte=14 '
MISMATCH_ALL=$(grep -ac 'MISMATCH' "$OUT/client.log")
MISMATCH=$(grep -a 'MISMATCH' "$OUT/client.log" | grep -Evc "$KNOWN_MISMATCH")
[ "$EXC" = 0 ] && [ "$NATIVE_FAIL" = 0 ] && [ "$MISMATCH" = 0 ] || STATUS=1
RESULT=PASS; [ "$STATUS" -eq 0 ] || RESULT=FAIL

{
  echo "# Automated projectile play test — $RESULT"
  echo
  echo "- Stamp: \`$STAMP\`, world \`$WORLD\`, character from the sandbox copy, PROJECTILE_LIVE=1, single player (local player = Main.myPlayer)"
  echo "- Client exit code: $RC (0 = every scenario passed, 5 = a scenario failed, 124 = timeout); wall time ${WALL}s"
  echo "- Build: $BUILD"
  echo "- World file: $WORLD_SOURCE, md5 \`$WORLD_MD5\`"
  echo "- Canonical saves (\`~/.cache/ref-sandbox-1\`, \`~/.local/share/Terraria\`): $SAVES; disposable copy: \`$CACHE\`"
  echo "- Log: exceptions (excluding known SDK probes) $EXC, native failures $NATIVE_FAIL, MISMATCH $MISMATCH new ($MISMATCH_ALL in all, the rest known: SetDefaults recordByte 163, the style-20-drill lab case)"
  echo
  echo "## Scenarios"
  echo
  if [ -f "$RESULT_FILE" ]; then
    echo '```'; grep -v '^counters=\|^ai_census=\|^kill_unsupported_types=\|^screenshots=' "$RESULT_FILE"; echo '```'
    echo
    echo "## Native-path counters (whole run)"
    echo
    echo '```'; grep '^counters=' "$RESULT_FILE" | sed 's/^counters=//' | tr ' ' '\n'; echo
    grep '^ai_census=\|^kill_unsupported_types=' "$RESULT_FILE"; echo '```'
    echo
    echo "killUnsupported counts Kill calls whose type the native Kill does not cover yet; they run the managed Kill (known, by"
    echo "design; the server smokes show 9). ai_census lists the AI styles that ran in this session (native vs managed calls)." 
  else
    echo "demo-result.txt missing: the client did not reach the end of the script (see client.log)."
  fi
  echo
  echo "## Per-phase counter deltas"
  echo
  echo '```'; cat "$OUT/phases.txt" 2>/dev/null; echo '```'
  echo
  echo "## Screenshots"
  echo
  for f in "$OUT"/*.png; do [ -e "$f" ] && echo "- \`$(basename "$f")\`"; done
  echo
  echo "PvP is out of scope: it needs two clients on a server with both players hostile."
  echo
  echo "First error lines in client.log (known SDK probes hidden):"
  echo '```'; grep -a 'Exception\|failed\|MISMATCH\|crash' "$OUT/client.log" | grep -Ev "$NOISE" | head -20 | cut -c1-300; echo '```'
} > "$OUT/REPORT.md"
echo "[playtest-auto] $RESULT — $OUT/REPORT.md"
exit "$STATUS"
