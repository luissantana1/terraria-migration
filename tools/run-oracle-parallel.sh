#!/usr/bin/env bash
# Run several oracle runs at once, one per slot (tools/run-oracle-server.sh, ORACLE_SLOT).
#
#   tools/run-oracle-parallel.sh <jobs-file>
#
# Each non-comment line of the jobs file is one run:
#   <slot> <out.txt> <ticks> [VAR=value ...]
# for example
#   3 reports/x/shadow.txt 600 PROJECTILE_LAB_GUARD=1 ORACLE_WAIT_CAP=1500 PROJECTILE_SHADOW=1
# The variables are passed through `env`, one word each, so nothing depends on the caller's shell
# splitting. Slots must be distinct. The whole batch holds a sleep inhibitor, and each run's stdout
# goes to <out.txt minus .txt>.log, exactly like a serial run's log.
set -euo pipefail
MIG_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
JOBS="${1:-}"
[ -f "$JOBS" ] || { echo "usage: $0 <jobs-file>" >&2; exit 2; }
cd "$MIG_ROOT"

declare -A seen=()
pids=()
logs=()
while read -r slot out ticks rest; do
  [ -z "${slot:-}" ] || [ "${slot:0:1}" = "#" ] && continue
  [[ "$slot" =~ ^[1-8]$ ]] || { echo "bad slot '$slot'" >&2; exit 2; }
  [ -z "${seen[$slot]:-}" ] || { echo "slot $slot used twice" >&2; exit 2; }
  seen[$slot]=1
  log="${out%.txt}.log"
  read -r -a vars <<< "${rest:-}"
  env "${vars[@]}" ORACLE_SLOT="$slot" \
    systemd-inhibit --what=idle:sleep --who=oracle-parallel --why="oracle slot $slot" \
    ./tools/run-oracle-server.sh Kingdom_of_Hoodlums "$out" "$ticks" > "$log" 2>&1 &
  pids+=("$!")
  logs+=("$log")
  echo "[parallel] slot $slot -> $log (pid $!)"
done < "$JOBS"

status=0
for i in "${!pids[@]}"; do
  if ! wait "${pids[$i]}"; then status=1; echo "[parallel] FAILED: ${logs[$i]}"; fi
done
for log in "${logs[@]}"; do
  echo "== $log"
  server=$(grep -o "reports/run-server-[0-9]*.log" "$log" | head -1 || true)
  [ -n "$server" ] && head -1 "$server"
  grep -E "wall=|INCOMPLETE|REFUSING" "$log" || true
done
exit "$status"
