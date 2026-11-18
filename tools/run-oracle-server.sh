#!/usr/bin/env bash
# Record one headless oracle run and stop.
#
#   tools/run-oracle-server.sh <world-name|path.wld> <out.txt> [ticks]
#
# Why headless: the windowed client cannot produce a reproducible run. Its draw path consumes the
# same `Main.rand` as the simulation, at a rate the game does not control; seven in-client fixes
# were tried and measured, all failed (LOG.md, "Step C (final)"). TerrariaServer has no draw path
# at all, so the whole class of nondeterminism is absent rather than suppressed.
#
# Safety rules, unchanged: the sandbox save directory only; never `pkill -f`; nothing is ever
# written into the Steam install.
set -euo pipefail

MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SANDBOX="/home/luis/.cache/ref-sandbox-1"

WORLD="${1:-}"
OUT="${2:-}"
TICKS="${3:-600}"
[ -n "$WORLD" ] && [ -n "$OUT" ] || { echo "usage: $0 <world-name|path.wld> <out.txt> [ticks]" >&2; exit 2; }

case "$WORLD" in
  */*) WORLD_PATH="$WORLD" ;;
  *)   WORLD_PATH="$SANDBOX/Worlds/${WORLD%.wld}.wld" ;;
esac
[ -f "$WORLD_PATH" ] || { echo "no such world: $WORLD_PATH" >&2; exit 2; }

EXE="$MIG_ROOT/build-server/TerrariaServer.exe"
[ -f "$EXE" ] || { echo "not built: $EXE  (run tools/build-server.sh)" >&2; exit 2; }

case "$OUT" in /*) ;; *) OUT="$PWD/$OUT" ;; esac

# --- Concurrency guards (2026-11-18). ---------------------------------------------------------
# Three paths used to be shared between runs, and each is a way for one run to corrupt another:
#   1. A SURVIVING server. An oracle exception does not end the process -- other threads keep it
#      alive and the launcher has already returned. A survivor keeps writing its trace to the
#      ORACLE_HASH path it was given, so a later run told to use that same path has TWO writers on
#      one file, each flushing buffered chunks (Oracle.cs:150, AutoFlush false). That produces
#      exactly the signature behind the unexplained rng differences: wrong bytes at an offset,
#      which can later compare equal once the slower writer finishes. It also holds the port, which
#      is how a sequence of runs silently recorded 0 ticks.
#   2. The STAGED BINARY, runtime/TerrariaServer.exe, was copied unconditionally. Starting a run
#      while another is live truncates and rewrites the assembly the live one has mapped.
#   3. The LOG was one fixed path, so each run destroyed the previous run's diagnostics -- the
#      evidence you want precisely when something went wrong.
# Set ORACLE_FORCE=1 to clear a survivor with the sanctioned pattern instead of refusing. Never
# `pkill -f`: it has killed an agent's own shell.
EXISTING=$(ps -eo pid,args | awk '/TerrariaServer\.bin\.x86_64/ && !/awk/ {print $1}')
if [ -n "$EXISTING" ]; then
  if [ "${ORACLE_FORCE:-0}" = "1" ]; then
    echo "[run] clearing surviving server(s): $EXISTING"
    echo "$EXISTING" | xargs -r kill
    sleep 2
  else
    echo "[run] REFUSING: a TerrariaServer is already running (pid $EXISTING)." >&2
    echo "[run] It may still be writing a trace, and two writers on one path corrupt both." >&2
    echo "[run] Clear it, or re-run with ORACLE_FORCE=1." >&2
    exit 3
  fi
fi

LOG="$MIG_ROOT/reports/run-server-$$.log"
mkdir -p "$SANDBOX" "$(dirname "$OUT")" "$MIG_ROOT/reports"
# A stale trace at this path cannot survive into the new run's bytes (Oracle.cs opens with
# append:false, which truncates), but removing it first makes "the run never wrote" distinguishable
# from "the run wrote the same thing", which a comparison otherwise cannot tell apart.
rm -f "$OUT"
cp "$EXE" "$MIG_ROOT/runtime/TerrariaServer.exe"
echo "[run] headless world=$WORLD_PATH ticks=$TICKS out=$OUT log=$LOG"

cd "$MIG_ROOT/runtime"
# -world starts immediately instead of showing the interactive world picker; the server otherwise
# reads from stdin, so stdin is closed to make a stall obvious rather than silent.
env ORACLE_HASH="$OUT" ORACLE_TICKS="$TICKS" \
    ./TerrariaServer -world "$WORLD_PATH" -savedirectory "$SANDBOX" -noupnp \
    > "$LOG" 2>&1 < /dev/null &
RUN_PID=$!

for _ in $(seq 1 180); do
  kill -0 "$RUN_PID" 2>/dev/null || break
  sleep 1
done

if kill -0 "$RUN_PID" 2>/dev/null; then
  echo "[run] still alive after 180s, stopping by pid"
  ps -eo pid,args | awk '/TerrariaServer\.bin\.x86_64/ && !/awk/ {print $1}' | xargs -r kill
  wait "$RUN_PID" 2>/dev/null || true
fi

LINES=$(wc -l < "$OUT" 2>/dev/null || echo 0)
echo "[run] done, $LINES ticks recorded in $OUT"
echo "[run] server output: $LOG"
if [ "$LINES" -eq 0 ]; then
  echo "[run] --- last 15 lines ---"; tail -15 "$LOG" || true
fi

echo "[check] world  $(md5sum "$HOME/.local/share/Terraria/Worlds/"*.wld 2>/dev/null | head -1 | cut -d' ' -f1) (expect 36be1e8e59558b175afd4db6303424b8)"
