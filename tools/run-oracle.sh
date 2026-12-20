#!/usr/bin/env bash
# Record one oracle run and stop. This is the only sanctioned way to run either build.
#
#   tools/run-oracle.sh pristine <world-name> <out.txt> [ticks]
#
# Plan 72, 10a.14: the `host` arm (the windowed C# client, instrumented) is RETIRED: the native client replaces it
# (tools/run-native-preview.sh) and the headless host is the oracle (tools/run-oracle-server.sh). The `pristine` arm is the vanilla
# reference and stays.
#
# It stages the chosen build into runtime/, runs it under the game's bundled Mono with the oracle
# recording, and waits for it to exit on its own (ORACLE_TICKS makes it do so -- vanilla never
# exits). If it has not exited by the timeout it is stopped by pid.
#
# Safety rules, not optional:
#   - the save directory is always the sandbox, never the real saves
#   - the process is stopped by matching argv and killing those pids, NEVER with `pkill -f`,
#     which has killed an operator's own shell on this machine
#   - nothing is ever written into the Steam install; runtime/Content and runtime/lib64 are
#     symlinks into it and are read-only here
set -euo pipefail

MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SANDBOX="/home/luis/.cache/ref-sandbox-1"

ARM="${1:-}"
WORLD="${2:-}"
OUT="${3:-}"
TICKS="${4:-600}"

case "$ARM" in
  host)     echo "the host arm (the windowed C# client) is retired (plan 72, 10a.14): use tools/run-native-preview.sh (native client) or tools/run-oracle-server.sh (headless host)" >&2; exit 2 ;;
  pristine) EXE="$MIG_ROOT/build-pristine/Terraria.exe" ;;
  *) echo "usage: $0 pristine <world-name> <out.txt> [ticks]" >&2; exit 2 ;;
esac
[ -n "$WORLD" ] && [ -n "$OUT" ] || { echo "usage: $0 pristine <world-name|path.wld> <out.txt> [ticks]" >&2; exit 2; }

# REF_WORLD is handed straight to WorldFile.GetAllMetadata(), which takes a PATH, not a name
# (host/Terraria/Main.cs:63370 -> :64002). Accept a bare name for convenience and resolve it
# against the sandbox's Worlds directory.
case "$WORLD" in
  */*) WORLD_PATH="$WORLD" ;;
  *)   WORLD_PATH="$SANDBOX/Worlds/${WORLD%.wld}.wld" ;;
esac
[ -f "$WORLD_PATH" ] || { echo "no such world: $WORLD_PATH" >&2; exit 2; }
[ -f "$EXE" ] || { echo "not built: $EXE" >&2; exit 2; }

# The launcher cd's into runtime/, so a relative output path would land there. Absolutise first.
case "$OUT" in /*) ;; *) OUT="$PWD/$OUT" ;; esac

# --- Concurrency guards (2026-11-18), mirrored from tools/run-oracle-server.sh. ----------------
# Same three hazards as the server arm: a surviving game keeps writing its trace to the ORACLE_HASH
# path (two writers on one file); the staged binary runtime/Terraria.exe was copied unconditionally
# (a live game's mapped assembly gets truncated); and the log was one fixed path, so each run
# destroyed the previous run's diagnostics. The process match is this arm's own: Terraria.bin.x86_64.
# TerrariaServer.bin.x86_64 does not match it (the word Server sits between the two names).
# ORACLE_FORCE=1 clears a survivor with the sanctioned pattern instead of refusing. Never `pkill -f`.
EXISTING=$(ps -eo pid,args | awk '/Terraria\.bin\.x86_64/ && !/awk/ {print $1}')
if [ -n "$EXISTING" ]; then
  if [ "${ORACLE_FORCE:-0}" = "1" ]; then
    echo "[run] clearing surviving game(s): $EXISTING"
    echo "$EXISTING" | xargs -r kill
    sleep 2
  else
    echo "[run] REFUSING: a Terraria game is already running (pid $EXISTING)." >&2
    echo "[run] It may still be writing a trace, and two writers on one path corrupt both." >&2
    echo "[run] Clear it, or re-run with ORACLE_FORCE=1." >&2
    exit 3
  fi
fi

LOG="$MIG_ROOT/reports/run-$ARM-$$.log"
mkdir -p "$SANDBOX" "$(dirname "$OUT")" "$MIG_ROOT/reports"
# Remove any stale trace first, so "the run never wrote" is distinguishable from "the run wrote the same bytes".
rm -f "$OUT"
cp "$EXE" "$MIG_ROOT/runtime/Terraria.exe"
echo "[run] arm=$ARM world=$WORLD_PATH ticks=$TICKS out=$OUT"

# Both arms enter the world through Oracle.cs (ORACLE_WORLD), never through the hook's REF_WORLD.
# The baseline tree has no hook at all, and using two different entry paths would mean the A/B
# measured the paths as much as the code. Every REF_* is left unset, so in the host arm
# RefHookUpdate returns at its master gate and all 89 probes are inert -- which is exactly the
# condition the A/B needs.
#
# ORACLE_NOPAUSE: Terraria pauses when its window loses focus, and a run launched behind another
# window then records the same frozen state for every tick. Observed directly: one 600-tick run
# produced 1 distinct hash where its pair produced 599.
cd "$MIG_ROOT/runtime"
# ORACLE_INPUT_REPLAY / ORACLE_INPUT_RECORD pass through from the caller's environment.
env ORACLE_HASH="$OUT" ORACLE_TICKS="$TICKS" ORACLE_WORLD="$WORLD_PATH" ORACLE_NOPAUSE=1 \
    ./Terraria -savedirectory "$SANDBOX" > "$LOG" 2>&1 &
RUN_PID=$!

# Give it a generous ceiling: load plus the recorded ticks. It should exit by itself.
for _ in $(seq 1 180); do
  kill -0 "$RUN_PID" 2>/dev/null || break
  sleep 1
done

if kill -0 "$RUN_PID" 2>/dev/null; then
  echo "[run] still alive after 180s, stopping by pid"
  ps -eo pid,args | awk '/Terraria\.bin\.x86_64/ && !/awk/ {print $1}' | xargs -r kill
  wait "$RUN_PID" 2>/dev/null || true
fi

LINES=$(wc -l < "$OUT" 2>/dev/null || echo 0)
echo "[run] done, $LINES ticks recorded in $OUT"
echo "[run] game output: $LOG"
if [ "$LINES" -eq 0 ]; then
  echo "[run] --- last 15 lines of game output ---"
  tail -15 "$LOG" || true
fi

# The real saves must be untouched by any reference run.
echo "[check] world  $(md5sum "$HOME/.local/share/Terraria/Worlds/"*.wld 2>/dev/null | head -1 | cut -d' ' -f1) (expect 36be1e8e59558b175afd4db6303424b8)"
echo "[check] player $(md5sum "$HOME/.local/share/Terraria/Players/"*.plr 2>/dev/null | head -1 | cut -d' ' -f1) (expect f46dbbab3237b4372ebc3bdc4cfbe7dc)"
