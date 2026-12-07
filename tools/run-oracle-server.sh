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
RUNTIME="$MIG_ROOT/runtime"
PORT_ARGS=()
# --- Parallel slots (2026-11-27). ---------------------------------------------------------------
# ORACLE_SLOT=1..8 runs in its own runtime copy (runtime-slots/slotN), its own sandbox copy
# (~/.cache/ref-sandbox-slots/slotN, refreshed from ref-sandbox-1 every run, so the real sandbox is
# only read) and its own port (7777+N). The Rust library is copied into the slot and the slot's dllmap
# points at that copy, so a run is a snapshot of the build it started with: a later `cargo build`
# cannot reach it. Unset, the run is the original serial run in runtime/.
SLOT="${ORACLE_SLOT:-}"
if [ -n "$SLOT" ]; then
  [[ "$SLOT" =~ ^[1-8]$ ]] || { echo "ORACLE_SLOT must be 1..8" >&2; exit 2; }
  RUNTIME="$MIG_ROOT/runtime-slots/slot$SLOT"
  SANDBOX="/home/luis/.cache/ref-sandbox-slots/slot$SLOT"
  PORT_ARGS=(-port "$((7777 + SLOT))")
fi

WORLD="${1:-}"
OUT="${2:-}"
TICKS="${3:-600}"
[ -n "$WORLD" ] && [ -n "$OUT" ] || { echo "usage: $0 <world-name|path.wld> <out.txt> [ticks]" >&2; exit 2; }

case "$WORLD" in
  */*) WORLD_PATH="$WORLD" ;;
  *)   WORLD_PATH="/home/luis/.cache/ref-sandbox-1/Worlds/${WORLD%.wld}.wld" ;;  # a slot re-points this to its copy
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
# Servers are matched by their working directory, so a slot only sees its own server and a serial
# run only the one in runtime/.
servers_in() { local dir; dir=$(readlink -f "$1"); ps -eo pid,args | awk '/TerrariaServer\.bin\.x86_64/ && !/awk/ {print $1}' | while read -r pid; do [ "$(readlink -f "/proc/$pid/cwd" 2>/dev/null)" = "$dir" ] && echo "$pid"; done; true; }
mkdir -p "$RUNTIME"
EXISTING=$(servers_in "$RUNTIME")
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
if [ -n "$SLOT" ]; then
  rm -rf "$SANDBOX"; mkdir -p "$(dirname "$SANDBOX")"; cp -a /home/luis/.cache/ref-sandbox-1 "$SANDBOX"
  # The slot runtime is a full copy (not hard links: a server writing a shared inode would reach every slot).
  rsync -a --delete --exclude TerrariaServer.exe --exclude TerrariaServer.exe.config --exclude libterraria_rs.so "$MIG_ROOT/runtime/" "$RUNTIME/"
  # ORACLE_SLOT_FROZEN=1 reruns the build already frozen in the slot (its server, library and dllmap), for comparing
  # runs on one build after the tree has moved on.
  if [ "${ORACLE_SLOT_FROZEN:-0}" = "1" ]; then
    [ -f "$RUNTIME/TerrariaServer.exe" ] && [ -f "$RUNTIME/libterraria_rs.so" ] || { echo "[run] slot $SLOT has no frozen build" >&2; exit 2; }
    EXE="$RUNTIME/TerrariaServer.exe"
  else
    cp "$MIG_ROOT/rust/target/release/libterraria_rs.so" "$RUNTIME/libterraria_rs.so"
  fi
  [ "${ORACLE_SLOT_FROZEN:-0}" = "1" ] || sed "s#target=\"[^\"]*libterraria_rs.so\"#target=\"$RUNTIME/libterraria_rs.so\"#" "$MIG_ROOT/runtime/TerrariaServer.exe.config" > "$RUNTIME/TerrariaServer.exe.config"
  grep -q "target=\"$RUNTIME/libterraria_rs.so\"" "$RUNTIME/TerrariaServer.exe.config" || { echo "[run] slot dllmap rewrite failed" >&2; exit 2; }
  case "$WORLD" in */*) ;; *) WORLD_PATH="$SANDBOX/Worlds/${WORLD%.wld}.wld" ;; esac
fi
mkdir -p "$SANDBOX" "$(dirname "$OUT")" "$MIG_ROOT/reports"
# A stale trace at this path cannot survive into the new run's bytes (Oracle.cs opens with
# append:false, which truncates), but removing it first makes "the run never wrote" distinguishable
# from "the run wrote the same thing", which a comparison otherwise cannot tell apart.
rm -f "$OUT"
[ "$EXE" -ef "$RUNTIME/TerrariaServer.exe" ] || cp "$EXE" "$RUNTIME/TerrariaServer.exe"
echo "[run] headless world=$WORLD_PATH ticks=$TICKS out=$OUT log=$LOG${SLOT:+ slot=$SLOT}"

cd "$RUNTIME"
# -world starts immediately instead of showing the interactive world picker; the server otherwise
# reads from stdin, so stdin is closed to make a stall obvious rather than silent.
# The wait cap is the only thing a long guarded run needs changed. Default 180 s; a laboratory run
# that the guard slows down sets ORACLE_WAIT_CAP. Every message below prints the value in force, so a
# capped log can never be read as having been capped at some other time.
WAIT_CAP="${ORACLE_WAIT_CAP:-180}"
# The first line of every log records the configuration that produced it, before any server output.
# A count can then always be traced to its guard, shadow, live, filter, tick and cap settings.
cfg() { if [ -n "${!1+x}" ]; then printf '%s=%s' "$1" "${!1}"; else printf '%s=unset' "$1"; fi; }
{
  printf '[run-config] build=%s ticks=%s cap=%ss slot=%s%s ' "$(md5sum < "$EXE" | cut -c1-12)" "$TICKS" "$WAIT_CAP" "${SLOT:-serial}" "$([ "${ORACLE_SLOT_FROZEN:-0}" = "1" ] && echo /frozen)"
  cfg PROJECTILE_LAB_GUARD; printf ' '; cfg TILE_GRID_SHADOW; printf ' '; cfg RUST_LIVE; printf ' '
  cfg PLAYER_LIVE; printf " "; cfg NPC_LIVE; printf " "; cfg NPC_FRAME_SIM; printf " "; cfg PROJECTILE_LIVE; printf " "; cfg SIM_LIVE; printf " "; cfg SIM_EFFECTS; printf " "
  cfg PROJECTILE_SHADOW; printf ' '; cfg PROJECTILE_KILL_LAB_FILTER; printf ' '
  cfg ITEM_LIVE; printf ' '; cfg ITEM_DEFAULTS_LIVE; printf ' '; cfg RECIPE_LIVE; printf ' '; cfg LOOT_LIVE; printf ' '; cfg DROPS_LIVE; printf ' '; cfg DROPS_SWEEP; printf ' '; cfg SHOPS_LIVE; printf ' '; cfg SHOPS_SWEEP; printf '\n'
  # No display: a crashing server must not open a crash window on the user's desktop (it then also exits instead of
  # waiting on the window until the cap).
  env -u DISPLAY -u WAYLAND_DISPLAY ORACLE_HASH="$OUT" ORACLE_TICKS="$TICKS" \
    ./TerrariaServer -world "$WORLD_PATH" -savedirectory "$SANDBOX" "${PORT_ARGS[@]}" -noupnp < /dev/null 2>&1
} > "$LOG" &
RUN_PID=$!
START=$(date +%s)
CAPPED=no
for _ in $(seq 1 "$WAIT_CAP"); do
  kill -0 "$RUN_PID" 2>/dev/null || break
  sleep 1
done

if kill -0 "$RUN_PID" 2>/dev/null; then
  CAPPED=yes
  echo "[run] still alive after ${WAIT_CAP}s (cap), stopping by pid"
  servers_in "$RUNTIME" | xargs -r kill
  wait "$RUN_PID" 2>/dev/null || true
fi
echo "[run] wall=$(( $(date +%s) - START ))s cap=${WAIT_CAP}s capped=$CAPPED"

LINES=$(wc -l < "$OUT" 2>/dev/null || echo 0)
echo "[run] done, $LINES ticks recorded in $OUT"
echo "[run] server output: $LOG"
if [ "$LINES" -eq 0 ]; then
  echo "[run] --- last 15 lines ---"; tail -15 "$LOG" || true
fi

# A kill count is reported only from a complete run. The snapshot line is printed at the end of the
# projectile sweep, so a log without it was cut off (capped, crashed or stalled), and any integer read
# from it would be a floor presented as a total. Such a run reports no count and exits non-zero.
INCOMPLETE=0
if [ "${PROJECTILE_SHADOW:-}" = "1" ]; then
  SNAPSHOT=$(grep '\[PROJECTILE\] snapshot ticks=' "$LOG" | tail -1 || true)
  if [ -n "$SNAPSHOT" ]; then
    echo "[run] kill=$(printf '%s' "$SNAPSHOT" | grep -o ' kill=[0-9]*' | tail -1 | cut -d= -f2)"
  else
    INCOMPLETE=1
    echo "[run] INCOMPLETE RUN: no [PROJECTILE] snapshot in $LOG; no kill count reported"
  fi
fi

echo "[check] world  $(md5sum "$HOME/.local/share/Terraria/Worlds/"*.wld 2>/dev/null | head -1 | cut -d' ' -f1) (expect 36be1e8e59558b175afd4db6303424b8)"
[ "$INCOMPLETE" -eq 0 ] || exit 4
