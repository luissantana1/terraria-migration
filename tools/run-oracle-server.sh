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
LOG="$MIG_ROOT/reports/run-server.log"
mkdir -p "$SANDBOX" "$(dirname "$OUT")" "$MIG_ROOT/reports"
cp "$EXE" "$MIG_ROOT/runtime/TerrariaServer.exe"
echo "[run] headless world=$WORLD_PATH ticks=$TICKS out=$OUT"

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
