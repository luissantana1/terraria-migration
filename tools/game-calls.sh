#!/usr/bin/env bash
# Plan 75, 15b-1: vanilla's code plays a test scene of wiring (reference/recorder/StateScene.cs), the native code repeats its calls and must
# end in the same state after each group of calls, random stream included. About half a minute.
#   tools/game-calls.sh [SEED] [--compare]      --compare: only compare with the scene recorded last
# WORLD=, PLAYER=: other files than the sandbox's (copied, never written). Needs tools/build-recorder.sh and `cargo build --release -p trs_game`.
set -euo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"; D="${STATE_DIR:-$HOME/.cache/trs-state}/wires"; SEED="${1:-12345}"
. "$M/tools/recorder-slot.sh"
if [ "$SEED" != --compare ] && [ "${2:-}" != --compare ]; then
  B="$HOME/.cache/ref-sandbox-1"; RT="$M/runtime-slots/state-wires"; SB="$D/save"; R=0
  rm -rf "$D"; mkdir -p "$SB/Worlds" "$SB/Players"
  cp "${WORLD:-$B/Worlds/Kingdom_of_Hoodlums.wld}" "$SB/Worlds/world.wld"; cp "${PLAYER:-$(ls "$B"/Players/*.plr | head -1)}" "$SB/Players/player.plr"
  recorder_slot "$RT"
  ( cd "$RT"; env -u DISPLAY -u WAYLAND_DISPLAY MONO_IOMAP=all STATE_DUMP="$D" STATE_DUMP_TICKS=load STATE_SCENE=wires STATE_SEED="$SEED" \
    STATE_DUMP_RULES="$M/tools/worldgen-translate/state.txt" STATE_WORLD="$SB/Worlds/world.wld" STATE_PLAYER="$SB/Players/player.plr" \
    timeout 170 "$RT/Recorder.bin.x86_64" -savedirectory "$SB" < /dev/null > "$D/host.log" 2>&1 ) || R=$?
  rm -rf "$RT" "$SB"; grep -a '\[SCENE\]' "$D/host.log" | cut -c1-120 || true
  [ "$R" = 0 ] || { echo "vanilla ended with $R; see $D/host.log" >&2; exit 1; }
fi
[ -f "$D/calls.txt" ] || { echo "the scene did not end; it was at: $(cat "$D/at.txt" 2>/dev/null)" >&2; exit 1; }
"$M/rust/target/release/game_calls_check" "$D"
if "$M/rust/target/release/game_calls_check" "$D" --mistake > /dev/null; then echo "a wire taken out was NOT noticed" >&2; exit 1; fi
echo "a wire taken out of the world is noticed"
