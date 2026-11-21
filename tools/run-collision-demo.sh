#!/usr/bin/env bash
# Visible two-pass client validation for the completed Collision migration.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"; SOURCE=/home/luis/.cache/ref-sandbox-1; WORLD="${1:-Kingdom_of_Hoodlums}"; WORLD="${WORLD%.wld}"; STAMP="$(date +%Y%m%d-%H%M%S)"; OUT="$ROOT/reports/collision-demo-$STAMP"; CACHE="/home/luis/.cache/terraria-collision-demo/$STAMP"; STATUS=0
mkdir -p "$OUT" "$CACHE"
hash_tree(){ local root="$1" out="$2"; if [ -d "$root" ]; then find "$root" -type f -print0|sort -z|xargs -0 -r sha256sum > "$out"; else : > "$out"; fi; }
hash_tree "$SOURCE" "$OUT/source-before.sha256";hash_tree /home/luis/.local/share/Terraria/Players "$OUT/players-before.sha256";hash_tree /home/luis/.local/share/Terraria/Worlds "$OUT/worlds-before.sha256"
(cd "$ROOT/rust"&&cargo test --release&&cargo build --release)>"$OUT/rust.log" 2>&1||STATUS=1
"$ROOT/tools/build-host.sh">"$OUT/client-build.log" 2>&1||STATUS=1
if [ "$STATUS" -eq 0 ];then cp "$ROOT/build-host/Terraria.exe" "$ROOT/runtime/Terraria.exe";fi
run_arm(){ local arm="$1" live="$2";local save="$CACHE/$arm" armout="$OUT/$arm";mkdir -p "$save" "$armout";cp -a "$SOURCE/." "$save/";hash_tree "$save" "$armout/save-before.sha256";local envs=(COLLISION_DEMO=1 COLLISION_DEMO_OUT="$armout" ORACLE_HASH="$armout/oracle.txt" ORACLE_WORLD="$save/Worlds/$WORLD.wld" ORACLE_NOPAUSE=1 SHADOW_OUT="$armout/shadow.txt");if [ "$live" = 1 ];then envs+=(RUST_LIVE=1);else envs+=(COLLISION_COMPLETE_SHADOW=1);fi;(cd "$ROOT/runtime"&&timeout --signal=TERM "${COLLISION_DEMO_TIMEOUT:-240}s" env "${envs[@]}" ./Terraria -savedirectory "$save")>"$armout/client.log" 2>&1;local rc=$?;echo "$rc">"$armout/exit-code.txt";hash_tree "$save" "$armout/save-after.sha256";return "$rc";}
if [ "$STATUS" -eq 0 ];then run_arm shadow 0||STATUS=1;fi;if [ "$STATUS" -eq 0 ];then run_arm rust-live 1||STATUS=1;fi
for arm in shadow rust-live;do d="$OUT/$arm";grep -q '^status=PASS$' "$d/demo-result.txt" 2>/dev/null||STATUS=1;grep -q '^mismatches=0$' "$d/demo-result.txt" 2>/dev/null||STATUS=1;cmp -s "$d/save-before.sha256" "$d/save-after.sha256"||STATUS=1;for shot in 00-setup 01-steps 02-conveyor 03-sticky-hazard 04-switch-laser 05-restored;do [ -s "$d/$shot.png" ]||STATUS=1;done;done
PHASES=missing;if [ -f "$OUT/shadow/phases.txt" ]&&[ -f "$OUT/rust-live/phases.txt" ];then if cmp -s "$OUT/shadow/phases.txt" "$OUT/rust-live/phases.txt";then PHASES=identical;else PHASES=DIFFERENT;diff -u "$OUT/shadow/phases.txt" "$OUT/rust-live/phases.txt">"$OUT/phase-diff.txt"||true;STATUS=1;fi;fi
hash_tree "$SOURCE" "$OUT/source-after.sha256";hash_tree /home/luis/.local/share/Terraria/Players "$OUT/players-after.sha256";hash_tree /home/luis/.local/share/Terraria/Worlds "$OUT/worlds-after.sha256";SAVES=unchanged;for n in source players worlds;do cmp -s "$OUT/$n-before.sha256" "$OUT/$n-after.sha256"||{ SAVES=CHANGED;STATUS=1;};done
RESULT=PASS;[ "$STATUS" -eq 0 ]||RESULT=FAIL
apply_patch <<PATCH
*** Begin Patch
*** Add File: $OUT/REPORT.md
+# Automatic Collision Demo — $RESULT
+
+- World: \`$WORLD\`
+- Shadow/live phase states: $PHASES
+- Canonical saves: $SAVES
+- Disposable saves: \`$CACHE\`
+- Demonstrated: step up/down, conveyors, sticky and hazard contacts, switches, tile impacts, and laser obstruction.
+
+Screenshots, phase traces, complete client logs, bridge logs, and save hashes are stored beside this report.
*** End Patch
PATCH
echo "[collision-demo] $RESULT — $OUT/REPORT.md";exit "$STATUS"
