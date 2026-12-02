#!/usr/bin/env bash
# Automated client play test of the Player module (plans/58, gate D5).
#
#   tools/run-player-playtest-auto.sh [world]      (default world: Kingdom_of_Hoodlums)
#
# Builds the Rust library (release) and the patched client, installs the client into runtime/, copies the sandbox saves
# (~/.cache/ref-sandbox-1) to a disposable directory, and runs the client with RUST_LIVE=1 (player, NPC and projectile native)
# and PLAYER_PLAYTEST=1 (csharp/client/PortDiag/PlayerPlaytest.cs): eight groups of scripted phases with the LOCAL player
# (Main.myPlayer) driven through its real input path (spawn and bed spawn, movement, item use, hurt and death, teleports,
# luck and torches, equipment, buffs). Screenshots, per-phase per-entry counter deltas, the bridge summary.
# Output: reports/player-playtest-auto-<stamp>/ (REPORT.md, demo-result.txt, phases.txt, client.log, *.png). The canonical
# saves (~/.cache/ref-sandbox-1 and ~/.local/share/Terraria) are hashed before and after and must be unchanged.
# PASS: no "[PLAYER] native entry N failed" or "threw like pristine" line, no script error, saves unchanged, exit 0.
# PLAYER_PLAYTEST_ONLY=03,05 runs a subset (phase name prefixes, e.g. 03 or 18-melee); PLAYTEST_SKIP_BUILD=1 skips the builds
# (uses the installed runtime/Terraria.exe); PLAYTEST_TIMEOUT (seconds, default 1500); PLAYTEST_MANAGED=1 runs the same script
# without RUST_LIVE (the managed Player, a baseline for triaging a failed behaviour check); PLAYTEST_TAG=<text> is appended
# to the report directory name; PLAYTEST_DRY_WORLD=1 keeps the sandbox world instead of the real save's copy.
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SOURCE="$HOME/.cache/ref-sandbox-1"
REAL="$HOME/.local/share/Terraria"
WORLD="${1:-Kingdom_of_Hoodlums}"; WORLD="${WORLD%.wld}"
STAMP="$(date +%Y%m%d-%H%M%S)"
MANAGED="${PLAYTEST_MANAGED:-0}"
SUFFIX=""; [ "$MANAGED" = 1 ] && SUFFIX="-managed"; [ -n "${PLAYTEST_TAG:-}" ] && SUFFIX="$SUFFIX-${PLAYTEST_TAG}"
OUT="$ROOT/reports/player-playtest-auto-$STAMP$SUFFIX"
CACHE="$HOME/.cache/terraria-player-playtest-auto/$STAMP"
STATUS=0
mkdir -p "$OUT" "$CACHE"

hash_tree(){ if [ -d "$1" ]; then (cd "$1" && find . -type f -print0 | sort -z | xargs -0 -r sha256sum); fi; }
hash_tree "$SOURCE" > "$OUT/source-before.sha256"; hash_tree "$REAL" > "$OUT/real-before.sha256"

if pgrep -f '(^|/)Terraria\.bin\.x86_64( |$)|(^|/)TerrariaServer( |$)' >/dev/null; then
  { echo "Terraria/TerrariaServer is already running; close it first:"; pgrep -af '(^|/)Terraria\.bin\.x86_64( |$)|(^|/)TerrariaServer( |$)'; } | tee "$OUT/guard-failure.txt" >&2; exit 2
fi
# The client's AchievementManager calls SteamUser.GetSteamID() unconditionally, so a client started while Steam is not
# running dies in Main.Initialize (crash log: "Steamworks is not initialized"). That is the cause of the 2026-12-02 08:15
# failure (reports/player-playtest-auto-20261202-081501), not the item sweeps. Refuse to start without Steam.
if ! pgrep -x steam >/dev/null; then
  { echo "Steam is not running; the client needs it (Steamworks is initialized in Main.Initialize). Start Steam and rerun."; } | tee "$OUT/guard-failure.txt" >&2; exit 2
fi

BUILD="skipped"
if [ "${PLAYTEST_SKIP_BUILD:-0}" != 1 ]; then
  echo "[player-playtest-auto] building (Rust release, client)..."
  (cd "$ROOT/rust" && cargo build --release) > "$OUT/rust-build.log" 2>&1 || { echo "Rust build failed: $OUT/rust-build.log" >&2; exit 1; }
  "$ROOT/tools/build-host.sh" > "$OUT/client-build.log" 2>&1 || { echo "client build failed: $OUT/client-build.log" >&2; exit 1; }
  grep -q 'errors=0' "$OUT/client-build.log" || { echo "client build reported errors: $OUT/client-build.log" >&2; exit 1; }
  cp "$ROOT/build-host/Terraria.exe" "$ROOT/runtime/Terraria.exe"
  BUILD="$(grep -o 'csc exit=.*' "$OUT/client-build.log" | head -1)"
fi

cp -a "$SOURCE/." "$CACHE/"
# The sandbox world lost almost all its liquid in early November (0 water, 20 lava) and stays that way because
# oracle/mybase.txt depends on it. Play tests use the real save's copy of the world instead (read only), so the basins
# and oceans of the real world exist. PLAYTEST_DRY_WORLD=1 keeps the sandbox world.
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

if [ "$MANAGED" = 1 ]; then LIVE_DESC="managed Player (no RUST_LIVE)"; else LIVE_DESC="RUST_LIVE=1"; fi
echo "[player-playtest-auto] running the client ($LIVE_DESC, PLAYER_PLAYTEST=1, only=${PLAYER_PLAYTEST_ONLY:-all}); saves: $CACHE; out: $OUT"
START=$(date +%s)
if [ "$MANAGED" = 1 ]; then
  (cd "$ROOT/runtime" && timeout --signal=TERM --kill-after=20 "${PLAYTEST_TIMEOUT:-1500}s" env PLAYER_PLAYTEST=1 PLAYER_PLAYTEST_OUT="$OUT" PLAYER_PLAYTEST_ONLY="${PLAYER_PLAYTEST_ONLY:-}" \
    ORACLE_HASH="$OUT/oracle.txt" ORACLE_WORLD="$WORLD_PATH" ORACLE_NOPAUSE=1 ./Terraria -savedirectory "$CACHE") > "$OUT/client.log" 2>&1
else
  (cd "$ROOT/runtime" && timeout --signal=TERM --kill-after=20 "${PLAYTEST_TIMEOUT:-1500}s" env RUST_LIVE=1 PLAYER_PLAYTEST=1 PLAYER_PLAYTEST_OUT="$OUT" PLAYER_PLAYTEST_ONLY="${PLAYER_PLAYTEST_ONLY:-}" \
    ORACLE_HASH="$OUT/oracle.txt" ORACLE_WORLD="$WORLD_PATH" ORACLE_NOPAUSE=1 ./Terraria -savedirectory "$CACHE") > "$OUT/client.log" 2>&1
fi
RC=$?; echo "$RC" > "$OUT/exit-code.txt"; WALL=$(( $(date +%s) - START ))
rm -f "$OUT/oracle.txt"

# A crashed client can leave a zenity error dialog (or the binary itself) behind: stop those by PID.
LEFT=""
for pid in $(pgrep -f '(^|/)Terraria\.bin\.x86_64( |$)' ; pgrep -x zenity); do
  age=$(ps -o etimes= -p "$pid" 2>/dev/null | tr -d ' '); [ -n "$age" ] || continue
  if [ "$age" -le "$((WALL + 30))" ]; then LEFT="$LEFT $pid($(ps -o comm= -p "$pid"))"; kill "$pid" 2>/dev/null; fi
done
[ -n "$LEFT" ] && echo "stopped leftover processes:$LEFT" | tee "$OUT/leftover-processes.txt"

hash_tree "$SOURCE" > "$OUT/source-after.sha256"; hash_tree "$REAL" > "$OUT/real-after.sha256"
SAVES=unchanged
cmp -s "$OUT/source-before.sha256" "$OUT/source-after.sha256" && cmp -s "$OUT/real-before.sha256" "$OUT/real-after.sha256" || { SAVES=CHANGED; STATUS=1; }

RESULT_FILE="$OUT/demo-result.txt"
[ -f "$RESULT_FILE" ] && grep -q '^status=PASS$' "$RESULT_FILE" || STATUS=1
# Known SDK noise: the gamepad/keyboard SDK probes (no native library, no RGB device) throw inside the client at start-up.
NOISE='gpath.c:115|not supported: System.DllNotFoundException|DllNotFoundException|RGB'
EXC=$(grep -a 'Exception' "$OUT/client.log" | grep -Evc "$NOISE")
PLAYER_FAIL=$(grep -ac '\[PLAYER\] native entry [0-9]* failed\|\[PLAYER\] native entry [0-9]* threw like pristine\|\[PLAYER\] startup failed\|\[PLAYER\] pump self-check FAILED\|\[PLAYER\] layout mismatch' "$OUT/client.log")
SCRIPT_ERR=$(grep -ac '\[PLAYER-PLAYTEST\] error\|\[PLAYER-PLAYTEST\] phase .* threw' "$OUT/client.log")
SUMMARY_LINE=$(grep -a '^\[PLAYER\] update:' "$OUT/client.log" | tail -1)
[ "$EXC" = 0 ] && [ "$PLAYER_FAIL" = 0 ] && [ "$SCRIPT_ERR" = 0 ] || STATUS=1
RESULT=PASS; [ "$STATUS" -eq 0 ] || RESULT=FAIL

{
  echo "# Automated Player play test — $RESULT"
  echo
  echo "- Stamp: \`$STAMP\`, world \`$WORLD\`, character from the sandbox copy, $LIVE_DESC, single player (local player = Main.myPlayer), phases: ${PLAYER_PLAYTEST_ONLY:-all}"
  echo "- Client exit code: $RC (0 = every group passed, 5 = a failure was counted, 124 = timeout); wall time ${WALL}s"
  echo "- Build: $BUILD"
  echo "- World file: $WORLD_SOURCE, md5 \`$WORLD_MD5\`"
  echo "- Canonical saves (\`~/.cache/ref-sandbox-1\`, \`~/.local/share/Terraria\`): $SAVES; disposable copy: \`$CACHE\`"
  echo "- Log: exceptions (excluding known SDK probes) $EXC, player failure lines $PLAYER_FAIL, script errors $SCRIPT_ERR"
  echo "- Summary line: \`${SUMMARY_LINE:-missing}\`"
  echo
  echo "## Groups"
  echo
  if [ -f "$RESULT_FILE" ]; then
    echo '```'; grep -v '^entries_native_total=' "$RESULT_FILE" | grep -v '^  check \|^  phase '; echo '```'
    echo
    echo "## Behaviour checks (informational; they do not decide PASS)"
    echo
    echo '```'; grep '^  check ' "$RESULT_FILE"; echo '```'
    echo
    echo "## Per-phase counters (entry:native/managed/failures/threw, deltas over the phase)"
    echo
    echo '```'; grep '^  phase ' "$RESULT_FILE"; echo '```'
  else
    echo "demo-result.txt missing: the client did not reach the end of the script (see client.log)."
  fi
  echo
  echo "## Per-phase lines (phases.txt)"
  echo
  echo '```'; cat "$OUT/phases.txt" 2>/dev/null | cut -c1-600; echo '```'
  echo
  echo "## Failure and throw lines with their stacks"
  echo
  echo '```'; grep -a '\[PLAYER\] native entry [0-9]* failed\|threw like pristine\|\[PLAYER-PLAYTEST\] error\|\[PLAYER-PLAYTEST\] phase .* threw' -A3 "$OUT/client.log" | cut -c1-400 | head -80; echo '```'
  echo
  echo "## Screenshots"
  echo
  for f in "$OUT"/*.png; do [ -e "$f" ] && echo "- \`$(basename "$f")\`"; done
  echo
  echo "First error lines in client.log (known SDK probes hidden):"
  echo '```'; grep -a 'Exception\|failed\|crash\|threw' "$OUT/client.log" | grep -Ev "$NOISE" | head -20 | cut -c1-300; echo '```'
} > "$OUT/REPORT.md"
echo "[player-playtest-auto] $RESULT — $OUT/REPORT.md"
exit "$STATUS"
