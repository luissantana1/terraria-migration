#!/usr/bin/env bash
# Automated client play test of the NPC AI port (plans/57-npc-playtest.md).
#
#   tools/run-npc-playtest-auto.sh [world]      (default world: Kingdom_of_Hoodlums)
#
# Builds the Rust library (release) and the patched client, installs the client into runtime/, copies the sandbox saves
# (~/.cache/ref-sandbox-1) to a disposable directory, and runs the client with NPC_LIVE=1 and NPC_PLAYTEST=1
# (csharp/client/PortDiag/NpcPlaytest.cs): eight scripted scenarios with the local player (surface mobs, ranged and
# underground mobs, town NPCs, critters, pre-hardmode and hardmode bosses pushed through their phases, event enemies and
# pillars, death and respawn), then natural spawning (ABI 31) held in each biome, an event and a boss summon;
# screenshots, per-AI-style counters, per-entry update/spawn counters and the one-call walk line.
# Output: reports/npc-playtest-auto-<stamp>/ (REPORT.md, demo-result.txt, phases.txt, client.log, *.png). The canonical
# saves (~/.cache/ref-sandbox-1 and ~/.local/share/Terraria) are hashed before and after and must be unchanged.
# NPC_PLAYTEST_ONLY=01,05 runs a subset; PLAYTEST_SKIP_BUILD=1 skips the builds (uses the installed runtime/Terraria.exe);
# PLAYTEST_TIMEOUT (seconds, default 1500); PLAYTEST_MANAGED=1 runs the same script with the managed NPC AI (no NPC_LIVE),
# as a baseline for triaging a failed behaviour check; PLAYTEST_TAG=<text> is appended to the report directory name.
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SOURCE="$HOME/.cache/ref-sandbox-1"
REAL="$HOME/.local/share/Terraria"
WORLD="${1:-Kingdom_of_Hoodlums}"; WORLD="${WORLD%.wld}"
STAMP="$(date +%Y%m%d-%H%M%S)"
MANAGED="${PLAYTEST_MANAGED:-0}"
SUFFIX=""; [ "$MANAGED" = 1 ] && SUFFIX="-managed"; [ -n "${PLAYTEST_TAG:-}" ] && SUFFIX="$SUFFIX-${PLAYTEST_TAG}"
OUT="$ROOT/reports/npc-playtest-auto-$STAMP$SUFFIX"
CACHE="$HOME/.cache/terraria-npc-playtest-auto/$STAMP"
STATUS=0
mkdir -p "$OUT" "$CACHE"

hash_tree(){ if [ -d "$1" ]; then (cd "$1" && find . -type f -print0 | sort -z | xargs -0 -r sha256sum); fi; }
hash_tree "$SOURCE" > "$OUT/source-before.sha256"; hash_tree "$REAL" > "$OUT/real-before.sha256"

if pgrep -f '(^|/)Terraria\.bin\.x86_64( |$)|(^|/)TerrariaServer( |$)' >/dev/null; then
  { echo "Terraria/TerrariaServer is already running; close it first:"; pgrep -af '(^|/)Terraria\.bin\.x86_64( |$)|(^|/)TerrariaServer( |$)'; } | tee "$OUT/guard-failure.txt" >&2; exit 2
fi

BUILD="skipped"
if [ "${PLAYTEST_SKIP_BUILD:-0}" != 1 ]; then
  echo "[npc-playtest-auto] building (Rust release, client)..."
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

LIVE_ENV="NPC_LIVE=1"; [ "$MANAGED" = 1 ] && LIVE_ENV="NPC_LIVE=0"
echo "[npc-playtest-auto] running the client ($LIVE_ENV, NPC_PLAYTEST=1, only=${NPC_PLAYTEST_ONLY:-all}); saves: $CACHE; out: $OUT"
START=$(date +%s)
(cd "$ROOT/runtime" && timeout --signal=TERM --kill-after=20 "${PLAYTEST_TIMEOUT:-1500}s" env "$LIVE_ENV" NPC_PLAYTEST=1 NPC_PLAYTEST_OUT="$OUT" \
  ORACLE_HASH="$OUT/oracle.txt" ORACLE_WORLD="$WORLD_PATH" ORACLE_NOPAUSE=1 ./Terraria -savedirectory "$CACHE") > "$OUT/client.log" 2>&1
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
NOISE='gpath.c:115|not supported: System.DllNotFoundException|DllNotFoundException'
EXC=$(grep -a 'Exception' "$OUT/client.log" | grep -Evc "$NOISE")
NATIVE_FAIL=$(grep -ac '\[NPC\] native AI failed\|failed style\|ABI-2[0-9] [a-z ]*failed\|damage failed\|context AI failed\|native update entry [0-9]* failed\|native spawn entry [0-9]* failed' "$OUT/client.log")
NPC_LINE=$(grep -a '^\[NPC\] ai:' "$OUT/client.log" | tail -1)
UPDATE_LINE=$(grep -a '^\[NPC\] update:' "$OUT/client.log" | tail -1)
WALK_LINE=$(grep -a '^\[NPC\] walk:' "$OUT/client.log" | tail -1)
[ "$EXC" = 0 ] && [ "$NATIVE_FAIL" = 0 ] || STATUS=1
RESULT=PASS; [ "$STATUS" -eq 0 ] || RESULT=FAIL

{
  echo "# Automated NPC play test — $RESULT"
  echo
  echo "- Stamp: \`$STAMP\`, world \`$WORLD\`, character from the sandbox copy, $LIVE_ENV, single player (local player = Main.myPlayer), scenarios: ${NPC_PLAYTEST_ONLY:-all}"
  echo "- Client exit code: $RC (0 = every scenario passed, 5 = a scenario failed, 124 = timeout); wall time ${WALL}s"
  echo "- Build: $BUILD"
  echo "- World file: $WORLD_SOURCE, md5 \`$WORLD_MD5\`"
  echo "- Canonical saves (\`~/.cache/ref-sandbox-1\`, \`~/.local/share/Terraria\`): $SAVES; disposable copy: \`$CACHE\`"
  echo "- Log: exceptions (excluding known SDK probes) $EXC, native failure lines $NATIVE_FAIL"
  echo "- Summary line: \`${NPC_LINE:-missing}\`"
  echo "- Update line: \`${UPDATE_LINE:-missing}\`"
  echo "- Walk line: \`${WALK_LINE:-missing}\`"
  echo
  echo "## Scenarios"
  echo
  if [ -f "$RESULT_FILE" ]; then
    echo '```'; grep -v '^style_calls=\|^styles_without_calls=\|^styles_with_failures=\|^npc_summary=\|^screenshots=\|^entry_calls=\|^spawn_entry_calls=\|^walk=' "$RESULT_FILE"; echo '```'
    echo
    echo "## Per AI style native calls during the play test"
    echo
    echo "Format \`style:native\` (\`/mN\` managed calls, \`/FN\` native failures). Styles 0-127."
    echo
    echo '```'; grep '^style_calls=' "$RESULT_FILE" | sed 's/^style_calls=//' | tr ' ' '\n' | paste -sd' ' | fold -s -w 110; echo
    grep '^styles_without_calls=\|^styles_with_failures=\|^npc_summary=' "$RESULT_FILE"; echo '```'
    echo
    echo "## Per entry update and spawn calls during the play test"
    echo
    echo "Format \`entry:native/managed/failures\` (deltas over the script). Entries 16-129 are the update units 1-8; 144 SpawnNPC,"
    echo "160 FindSpawnTile, 161 PostCheckChosenSpawnTile, 162 SetSpawnFlagsForChosenTile, 163 SpawnOnPlayer, 164 SpawnBoss, 165 SpawnWOF,"
    echo "166 SpawnSkeletron, 176 SpawnAnNPC (units 11-14)."
    echo
    echo '```'; grep '^entry_calls=' "$RESULT_FILE" | sed 's/^entry_calls=//' | fold -s -w 110; echo
    grep '^spawn_entry_calls=\|^walk=' "$RESULT_FILE"; echo '```'
  else
    echo "demo-result.txt missing: the client did not reach the end of the script (see client.log)."
  fi
  echo
  echo "## Per-phase counters"
  echo
  echo "Per phase: player hits/damage, new hostile and town-NPC projectiles, native failures, per style \`style:native\`, and the"
  echo "other NPC types that were alive (boss parts, minions, spawned enemies)."
  echo
  echo '```'; cat "$OUT/phases.txt" 2>/dev/null; echo '```'
  echo
  echo "## Screenshots"
  echo
  for f in "$OUT"/*.png; do [ -e "$f" ] && echo "- \`$(basename "$f")\`"; done
  echo
  echo "First error lines in client.log (known SDK probes hidden):"
  echo '```'; grep -a 'Exception\|failed\|crash\|threw' "$OUT/client.log" | grep -Ev "$NOISE" | head -20 | cut -c1-300; echo '```'
} > "$OUT/REPORT.md"
echo "[npc-playtest-auto] $RESULT — $OUT/REPORT.md"
exit "$STATUS"
