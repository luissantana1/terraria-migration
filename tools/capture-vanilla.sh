#!/bin/bash
# Scripted capture of the REAL vanilla client (pristine decompile, built by tools/build-vanilla-capture.sh) for the compare against the
# port (plan 72, "10a vanilla-capture compare"). Same script as tools/capture-port.sh (tools/capture/<scene>.script), same world, the
# stand-in character, noon. Runs on COPIES only: a copy of the sandbox (world + config.json), HOME and XDG_* in a scratch folder; the real
# saves (~/.local/share/Terraria) and ~/.cache/ref-sandbox-1 are never opened for writing. The frame is read back from the game's own
# back buffer (GetBackBufferData after the draw, OnPostDraw) and saved as PNG; the game runs on SDL's offscreen video driver (a real FNA
# device, no window). usage: tools/capture-vanilla.sh [surface|forest|cave] [out dir]  (default out: scratch-repro/visual/capture/vanilla-<scene>)
set -u
MT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SCENE=${1:-surface}
OUT=${2:-$MT/scratch-repro/visual/capture/vanilla-$SCENE}
BASE=$MT/scratch-repro/vanilla-capture
RUN=$BASE/run
SB=$BASE/sandbox
WORLD=Kingdom_of_Hoodlums.wld
SCRIPT=$MT/tools/capture/$(case "$SCENE" in cave) echo cave;; death) echo death;; census) echo census;; arena) echo arena;; *) echo surface;; esac).script   # forest = the surface script away from the graveyard
[ -n "${SCRIPT_OVERRIDE:-}" ] && SCRIPT=$SCRIPT_OVERRIDE   # a trimmed script for quick runs
[ -e "$SCRIPT" ] || { echo "no script $SCRIPT"; exit 2; }
[ -e "$BASE/build/Terraria.exe" ] || { echo "build first: tools/build-vanilla-capture.sh"; exit 2; }
mkdir -p "$OUT" && rm -f "$OUT"/*.png "$OUT/ticks.csv" || exit 2
# The run folder: links to the game's runtime and its embedded libraries, our Terraria.exe, a scratch HOME.
rm -rf "$RUN" "$SB" && mkdir -p "$RUN/home" "$RUN/save" || exit 2
for f in "$MT"/runtime/* "$MT"/../terraria-reference/work/embedded/*.dll; do case "$f" in *.exe|*.exe.config|*crashlog.txt|*/libterraria_rs.so|*/trs_worldgen) ;; *) ln -s "$(realpath -s "$f")" "$RUN/" || exit 2 ;; esac; done
rm -f "$RUN/Terraria.bin.x86_64" && cp "$MT/runtime/Terraria.bin.x86_64" "$RUN/" || exit 2   # it looks for its files beside itself
cp "$BASE/build/Terraria.exe" "$RUN/Terraria.exe" || exit 2
cp -a $HOME/.cache/ref-sandbox-1 "$SB" || exit 2
python3 - "$SB/config.json" <<'PY' || exit 2
import json, sys
p = sys.argv[1]
d = json.load(open(p))
d.update({"Fullscreen": False, "WindowBorderless": False, "DisplayWidth": 1920, "DisplayHeight": 1018, "UIScale": 1.0, "ResetDefaultUIScale": False, "Zoom": 1.0})
d.setdefault("Language", "en-US")   # without it the original asks for the language first (settings made by the port)
json.dump(d, open(p, "w"), indent=2)
PY
TP=""; STRIKE=""; KILL=""
if [ "$SCENE" = arena ]; then :; elif [ "$SCENE" = census ]; then TP=1400,238; STRIKE="${CAP_STRIKE:-440,3,1,3,2}"; KILL=500; elif [ "$SCENE" = death ]; then TP=1400,238; KILL=40; elif [ "$SCENE" = cave ]; then TP=1818,578; elif [ "$SCENE" = forest ]; then TP=1400,238; STRIKE="${CAP_STRIKE:-440,3,1,3,2}"; else STRIKE="${CAP_STRIKE:-440,3,1,3,2}"; fi
cd "$RUN" || exit 2
env $([ "${CAP_WINDOW:-0}" = 1 ] || echo "-u DISPLAY -u WAYLAND_DISPLAY") $([ "${CAP_WINDOW:-0}" = 1 ] || echo SDL_VIDEODRIVER=offscreen) SDL_AUDIODRIVER=dummy MONO_IOMAP=all LD_LIBRARY_PATH=$RUN/lib64 \
  HOME=$RUN/home XDG_DATA_HOME=$RUN/home/.local/share XDG_CONFIG_HOME=$RUN/home/.config XDG_CACHE_HOME=$RUN/home/.cache \
  CAP_SCRIPT="$SCRIPT" CAP_OUT="$OUT" CAP_WORLD="$SB/Worlds/$WORLD" CAP_SAVE="$SB" CAP_SCENE=$SCENE CAP_STRIKE="$STRIKE" CAP_TELEPORT="$TP" CAP_KILL="$KILL" \
  timeout ${CAP_TIMEOUT:-600} ./Terraria.bin.x86_64 Terraria.exe > "$OUT/client.log" 2>&1
echo "vanilla exited with code $? (log $OUT/client.log)"
grep -E "^\[VC\]" "$OUT/client.log" | head -40
