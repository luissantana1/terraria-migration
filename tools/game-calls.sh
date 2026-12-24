#!/usr/bin/env bash
# Plan 75, 15b-1: vanilla's code plays a test scene on the C# host (csharp/common/PortDiag/StateScene.cs), the native code repeats its calls and must
# end in the same state after each group of calls, random stream included. 1-2 minutes; run it alone, under load its client gives up waiting.
#   tools/game-calls.sh [SEED] [--compare]      --compare: only compare with the scene recorded last
# Needs tools/build-server.sh and `cargo build --release -p trs_game -p trs_client`. The scene is in ~/.cache/trs-state/wires.
set -euo pipefail
M="$(cd "$(dirname "$0")/.." && pwd)"; D="${STATE_DIR:-$HOME/.cache/trs-state}/wires"; SEED="${1:-12345}"
if [ "$SEED" != --compare ] && [ "${2:-}" != --compare ]; then
  rm -f "$D/calls.txt"
  STATE_SEED="$SEED" STATE_SCENE=wires NATIVE_SIM=0 SIM_EFFECTS=0 SLOT="${SLOT:-state-a}" PORT="${PORT:-27191}" "$M/tools/state-dump.sh" wires "" 30 > /dev/null
  grep -a '\[SCENE\]' "$D/client.log" | cut -c1-120
fi
[ -f "$D/calls.txt" ] || { echo "the scene did not end; it was at: $(cat "$D/at.txt" 2>/dev/null)" >&2; exit 1; }
"$M/rust/target/release/game_calls_check" "$D"
if "$M/rust/target/release/game_calls_check" "$D" --mistake > /dev/null; then echo "a wire taken out was NOT noticed" >&2; exit 1; fi
echo "a wire taken out of the world is noticed"
