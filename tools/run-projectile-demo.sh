#!/usr/bin/env bash
# Visible two-pass client validation for ABI-23 lifecycle/Kill and ABI-24 bulk update ownership.
set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SOURCE="/home/luis/.cache/ref-sandbox-1"
WORLD="${1:-Kingdom_of_Hoodlums}"
WORLD="${WORLD%.wld}"
STAMP="$(date +%Y%m%d-%H%M%S)"
OUT="$ROOT/reports/projectile-demo-$STAMP"
CACHE="/home/luis/.cache/terraria-projectile-demo/$STAMP"
STATUS=0
mkdir -p "$OUT" "$CACHE"

hash_tree(){ local root="$1" out="$2";if [ -d "$root" ];then find "$root" -type f -print0|sort -z|xargs -0 -r sha256sum > "$out";else : > "$out";fi;}
hash_tree "$SOURCE" "$OUT/source-before.sha256"
hash_tree /home/luis/.local/share/Terraria/Players "$OUT/players-before.sha256"
hash_tree /home/luis/.local/share/Terraria/Worlds "$OUT/worlds-before.sha256"

(cd "$ROOT/rust"&&cargo test --release&&cargo build --release)>"$OUT/rust.log" 2>&1||STATUS=1
"$ROOT/tools/build-host.sh">"$OUT/client-build.log" 2>&1||STATUS=1
if pgrep -f 'Terraria\.bin\.x86_64' >/dev/null;then echo "Terraria is already running" > "$OUT/guard-failure.txt";STATUS=1;fi
if [ "$STATUS" -eq 0 ];then cp "$ROOT/build-host/Terraria.exe" "$ROOT/runtime/Terraria.exe";fi

run_arm(){
  local arm="$1" live="$2" rc
  local save="$CACHE/$arm" armout="$OUT/$arm"
  mkdir -p "$save" "$armout";cp -a "$SOURCE/." "$save/";hash_tree "$save" "$armout/save-before.sha256"
  local world_path="$save/Worlds/$WORLD.wld"
  if [ ! -f "$world_path" ];then echo "missing world: $world_path" > "$armout/launch-error.txt";return 2;fi
  local envs=(PROJECTILE_DEMO=1 PROJECTILE_DEMO_OUT="$armout" ORACLE_HASH="$armout/oracle.txt" ORACLE_WORLD="$world_path" ORACLE_NOPAUSE=1 SHADOW_OUT="$armout/shadow.txt")
  if [ "$live" = 1 ];then envs+=(PROJECTILE_LIVE=1);else envs+=(PROJECTILE_SHADOW=1);fi
  (cd "$ROOT/runtime"&&timeout --signal=TERM "${PROJECTILE_DEMO_TIMEOUT:-300}s" env "${envs[@]}" ./Terraria -savedirectory "$save")>"$armout/client.log" 2>&1
  rc=$?;echo "$rc">"$armout/exit-code.txt";hash_tree "$save" "$armout/save-after.sha256";return "$rc"
}

if [ "$STATUS" -eq 0 ];then run_arm shadow 0||STATUS=1;fi
if [ "$STATUS" -eq 0 ];then run_arm rust-live 1||STATUS=1;fi

for arm in shadow rust-live;do
  dir="$OUT/$arm"
  grep -q '^status=PASS$' "$dir/demo-result.txt" 2>/dev/null||STATUS=1
  grep -Eq '^kill_calls=[4-9][0-9]*$|^kill_calls=[4-9]$' "$dir/demo-result.txt" 2>/dev/null||STATUS=1
  grep -Eq '^spawn_calls=[5-9][0-9]*$|^spawn_calls=[5-9]$' "$dir/demo-result.txt" 2>/dev/null||STATUS=1
  grep -q '^unsupported=0$' "$dir/demo-result.txt" 2>/dev/null||STATUS=1
  grep -q '^mismatches=0$' "$dir/demo-result.txt" 2>/dev/null||STATUS=1
  grep -q '^movement=true$' "$dir/demo-result.txt" 2>/dev/null||STATUS=1
  if [ "$arm" = rust-live ];then grep -Eq '^scheduler_authoritative=[1-9][0-9]*$' "$dir/demo-result.txt" 2>/dev/null||STATUS=1;fi
  cmp -s "$dir/save-before.sha256" "$dir/save-after.sha256"||STATUS=1
  for shot in 00-setup 01-expiry 02-child 03-explosion 04-world-effect 05-restored;do [ -s "$dir/$shot.png" ]||STATUS=1;done
done

PHASES=missing
if [ -f "$OUT/shadow/phases.txt" ]&&[ -f "$OUT/rust-live/phases.txt" ];then
  if cmp -s "$OUT/shadow/phases.txt" "$OUT/rust-live/phases.txt";then PHASES=identical;else PHASES=DIFFERENT;diff -u "$OUT/shadow/phases.txt" "$OUT/rust-live/phases.txt">"$OUT/phase-diff.txt"||true;STATUS=1;fi
fi

hash_tree "$SOURCE" "$OUT/source-after.sha256"
hash_tree /home/luis/.local/share/Terraria/Players "$OUT/players-after.sha256"
hash_tree /home/luis/.local/share/Terraria/Worlds "$OUT/worlds-after.sha256"
SAVES=unchanged
for name in source players worlds;do cmp -s "$OUT/$name-before.sha256" "$OUT/$name-after.sha256"||{ SAVES=CHANGED;STATUS=1;};done
RESULT=PASS;[ "$STATUS" -eq 0 ]||RESULT=FAIL
cat > "$OUT/REPORT.md" <<EOF
# Automatic Projectile Lifecycle Demo — $RESULT

- World: \`$WORLD\`
- Shadow/live semantic phases: $PHASES
- Canonical saves: $SAVES
- Disposable saves: \`$CACHE\`
- Demonstrated: native-authoritative ordinary movement, ordinary expiry, child spawning, explosion/Damage ordering, type-80 world-tile effect, and exact arena/storage restoration.

Screenshots, semantic phase traces, complete client logs, bridge logs, build output, test output and save hashes are stored beside this report.
EOF
echo "[projectile-demo] $RESULT — $OUT/REPORT.md"
exit "$STATUS"
