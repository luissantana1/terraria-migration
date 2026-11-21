#!/usr/bin/env bash
# Visible two-pass client validation for complete migrated liquid ownership.
set -uo pipefail

MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SOURCE_SANDBOX="/home/luis/.cache/ref-sandbox-1"
DEMO_CACHE="/home/luis/.cache/terraria-liquid-demo"
WORLD_NAME="${1:-Kingdom_of_Hoodlums}"
WORLD_NAME="${WORLD_NAME%.wld}"
STAMP="$(date +%Y%m%d-%H%M%S)"
OUT_DIR="$MIG_ROOT/reports/liquid-demo-$STAMP"
RUN_CACHE="$DEMO_CACHE/$STAMP"
STATUS=0

mkdir -p "$OUT_DIR" "$RUN_CACHE"

hash_tree() {
  local root="$1"
  local out="$2"
  if [ -d "$root" ]; then
    find "$root" -type f -print0 | sort -z | xargs -0 -r sha256sum > "$out"
  else
    : > "$out"
  fi
}

echo "[liquid-demo] output: $OUT_DIR"
hash_tree "$SOURCE_SANDBOX" "$OUT_DIR/source-sandbox-before.sha256"
hash_tree "/home/luis/.local/share/Terraria/Players" "$OUT_DIR/normal-players-before.sha256"
hash_tree "/home/luis/.local/share/Terraria/Worlds" "$OUT_DIR/normal-worlds-before.sha256"

(
  cd "$MIG_ROOT/rust"
  cargo test --release
) > "$OUT_DIR/rust-test.log" 2>&1 || STATUS=1
(
  cd "$MIG_ROOT/rust"
  cargo build --release
) > "$OUT_DIR/rust-build.log" 2>&1 || STATUS=1
"$MIG_ROOT/tools/build-host.sh" > "$OUT_DIR/client-build.log" 2>&1 || STATUS=1

if [ "$STATUS" -ne 0 ]; then
  echo "[liquid-demo] build failed; see $OUT_DIR"
fi

EXISTING="$(ps -eo pid,args | awk '/Terraria\.bin\.x86_64/ && !/awk/ {print $1}')"
if [ -n "$EXISTING" ]; then
  echo "[liquid-demo] refusing to overwrite the staged client while Terraria is running: $EXISTING" | tee "$OUT_DIR/guard-failure.txt"
  STATUS=1
fi

if [ "$STATUS" -eq 0 ]; then
  cp "$MIG_ROOT/build-host/Terraria.exe" "$MIG_ROOT/runtime/Terraria.exe"
fi

run_arm() {
  local arm="$1"
  local live="$2"
  local save_dir="$RUN_CACHE/$arm"
  local arm_out="$OUT_DIR/$arm"
  local world_path="$save_dir/Worlds/$WORLD_NAME.wld"
  local rc

  mkdir -p "$save_dir" "$arm_out"
  cp -a "$SOURCE_SANDBOX/." "$save_dir/"
  if [ ! -f "$world_path" ]; then
    echo "missing sandbox world: $world_path" > "$arm_out/launch-error.txt"
    return 2
  fi
  hash_tree "$save_dir" "$arm_out/save-before.sha256"
  echo "[liquid-demo] launching $arm; watch the game window"
  (
    cd "$MIG_ROOT/runtime"
    if [ "$live" = "1" ]; then
      timeout --signal=TERM "${LIQUID_DEMO_TIMEOUT:-360}s" env \
        LIQUID_DEMO=1 LIQUID_DEMO_OUT="$arm_out" RUST_LIVE=1 \
        ORACLE_HASH="$arm_out/oracle.txt" ORACLE_WORLD="$world_path" ORACLE_NOPAUSE=1 \
        SHADOW_OUT="$arm_out/shadow.txt" \
        ./Terraria -savedirectory "$save_dir"
    else
      timeout --signal=TERM "${LIQUID_DEMO_TIMEOUT:-360}s" env \
        LIQUID_DEMO=1 LIQUID_DEMO_OUT="$arm_out" TILE_GRID_SHADOW=1 \
        ORACLE_HASH="$arm_out/oracle.txt" ORACLE_WORLD="$world_path" ORACLE_NOPAUSE=1 \
        SHADOW_OUT="$arm_out/shadow.txt" \
        ./Terraria -savedirectory "$save_dir"
    fi
  ) > "$arm_out/client.log" 2>&1
  rc=$?
  echo "$rc" > "$arm_out/exit-code.txt"
  hash_tree "$save_dir" "$arm_out/save-after.sha256"
  return "$rc"
}

if [ "$STATUS" -eq 0 ]; then
  run_arm shadow 0 || STATUS=1
fi
if [ "$STATUS" -eq 0 ]; then
  run_arm rust-live 1 || STATUS=1
fi

check_arm() {
  local arm="$1"
  local arm_out="$OUT_DIR/$arm"
  local expected=(00-setup 01-water 02-lava 03-honey 04-shimmer 05-water-lava 06-restored)
  grep -q '^status=PASS$' "$arm_out/demo-result.txt" 2>/dev/null || return 1
  grep -Eq '^liquid_calls=[1-9][0-9]*$' "$arm_out/demo-result.txt" || return 1
  grep -q '^liquid_mismatches=0$' "$arm_out/demo-result.txt" || return 1
  cmp -s "$arm_out/save-before.sha256" "$arm_out/save-after.sha256" || return 1
  for shot in "${expected[@]}"; do
    [ -s "$arm_out/$shot.png" ] || return 1
  done
}

if [ "$STATUS" -eq 0 ]; then
  check_arm shadow || STATUS=1
  check_arm rust-live || STATUS=1
	grep -Eq '^pump_calls=[1-9][0-9]*$' "$OUT_DIR/rust-live/demo-result.txt" || STATUS=1
	grep -Eq '^pump_multi_entry=[1-9][0-9]*$' "$OUT_DIR/rust-live/demo-result.txt" || STATUS=1
fi

PHASE_COMPARE="not run"
SCHEDULER_COMPARE="not run"
ORACLE_COMPARE="not run"
RAW_ORACLE_COMPARE="not run"
if [ -f "$OUT_DIR/shadow/phases.txt" ] && [ -f "$OUT_DIR/rust-live/phases.txt" ]; then
  if cmp -s "$OUT_DIR/shadow/phases.txt" "$OUT_DIR/rust-live/phases.txt"; then
    PHASE_COMPARE="identical"
  else
    PHASE_COMPARE="DIFFERENT"
    diff -u "$OUT_DIR/shadow/phases.txt" "$OUT_DIR/rust-live/phases.txt" > "$OUT_DIR/phase-diff.txt" || true
    STATUS=1
  fi
fi
if [ -f "$OUT_DIR/shadow/scheduler-events.txt" ] && [ -f "$OUT_DIR/rust-live/scheduler-events.txt" ]; then
  if cmp -s "$OUT_DIR/shadow/scheduler-events.txt" "$OUT_DIR/rust-live/scheduler-events.txt"; then
    SCHEDULER_COMPARE="identical"
  else
    SCHEDULER_COMPARE="DIFFERENT"
    diff -u "$OUT_DIR/shadow/scheduler-events.txt" "$OUT_DIR/rust-live/scheduler-events.txt" > "$OUT_DIR/scheduler-event-diff.txt" || true
    STATUS=1
  fi
fi
if [ -f "$OUT_DIR/shadow/oracle.txt" ] && [ -f "$OUT_DIR/rust-live/oracle.txt" ]; then
  sed -E 's/ hf=[^ ]+//; s/ gt=[^ ]+//' "$OUT_DIR/shadow/oracle.txt" > "$OUT_DIR/shadow/oracle-normalized.txt"
  sed -E 's/ hf=[^ ]+//; s/ gt=[^ ]+//' "$OUT_DIR/rust-live/oracle.txt" > "$OUT_DIR/rust-live/oracle-normalized.txt"
  if cmp -s "$OUT_DIR/shadow/oracle-normalized.txt" "$OUT_DIR/rust-live/oracle-normalized.txt"; then
    ORACLE_COMPARE="identical"
  else
    ORACLE_COMPARE="DIFFERENT"
    diff -u "$OUT_DIR/shadow/oracle-normalized.txt" "$OUT_DIR/rust-live/oracle-normalized.txt" > "$OUT_DIR/oracle-diff.txt" || true
  fi
  if cmp -s "$OUT_DIR/shadow/oracle.txt" "$OUT_DIR/rust-live/oracle.txt"; then
    RAW_ORACLE_COMPARE="identical"
  else
    RAW_ORACLE_COMPARE="different in visual-frame and/or elapsed-time fields (preserved)"
    diff -u "$OUT_DIR/shadow/oracle.txt" "$OUT_DIR/rust-live/oracle.txt" > "$OUT_DIR/oracle-raw-diff.txt" || true
  fi
fi

hash_tree "$SOURCE_SANDBOX" "$OUT_DIR/source-sandbox-after.sha256"
hash_tree "/home/luis/.local/share/Terraria/Players" "$OUT_DIR/normal-players-after.sha256"
hash_tree "/home/luis/.local/share/Terraria/Worlds" "$OUT_DIR/normal-worlds-after.sha256"
SOURCE_SAVES="unchanged"
NORMAL_SAVES="unchanged"
cmp -s "$OUT_DIR/source-sandbox-before.sha256" "$OUT_DIR/source-sandbox-after.sha256" || { SOURCE_SAVES="CHANGED"; STATUS=1; }
cmp -s "$OUT_DIR/normal-players-before.sha256" "$OUT_DIR/normal-players-after.sha256" || { NORMAL_SAVES="CHANGED"; STATUS=1; }
cmp -s "$OUT_DIR/normal-worlds-before.sha256" "$OUT_DIR/normal-worlds-after.sha256" || { NORMAL_SAVES="CHANGED"; STATUS=1; }

RESULT="PASS"
if [ "$STATUS" -ne 0 ]; then RESULT="FAIL"; fi
SHADOW_RESULT="missing"
LIVE_RESULT="missing"
if [ -f "$OUT_DIR/shadow/demo-result.txt" ]; then
  SHADOW_RESULT="$(tr '\n' ' ' < "$OUT_DIR/shadow/demo-result.txt")"
fi
if [ -f "$OUT_DIR/rust-live/demo-result.txt" ]; then
  LIVE_RESULT="$(tr '\n' ' ' < "$OUT_DIR/rust-live/demo-result.txt")"
fi
cat > "$OUT_DIR/REPORT.md" <<EOF
# Automatic Liquid Demo — $RESULT

- World: \`$WORLD_NAME\`
- C# shadow: $SHADOW_RESULT
- Rust live: $LIVE_RESULT
- Phase states: $PHASE_COMPARE
- Per-step scheduler/queue/tile states: $SCHEDULER_COMPARE
- Normalized whole-client oracle traces: $ORACLE_COMPARE (diagnostic; client draw RNG is not a liquid acceptance gate)
- Raw oracle traces: $RAW_ORACLE_COMPARE
- Source sandbox saves: $SOURCE_SAVES
- Normal Terraria saves: $NORMAL_SAVES
- Disposable saves: \`$RUN_CACHE\`

The screenshots and complete client, bridge, build, and test logs are stored beside this report.
Rust owns scheduler decisions, queue admission/deletion, merge selection, fast settlement, and each liquid-entry transition. C# retains tile/queue storage and executes ordered host-side effects.
EOF

echo "[liquid-demo] $RESULT"
echo "[liquid-demo] report: $OUT_DIR/REPORT.md"
exit "$STATUS"
