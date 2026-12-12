#!/usr/bin/env bash
# Usage: tools/ui-inworld-run.sh <letter> <UI_STATE>   (plan 70, 8c1)
# One headless UI_RECORD run of the draw probe (reports/draw-probe/Terraria.exe, built by tools/build-draw-probe.sh) on
# a fresh run folder reports/tmp-8/ui-<state>-<letter>, copied from reports/tmp-8/run-hud (runtime symlinks). Never
# overwrites: an existing folder stops the run. Output: <folder>/rec.jsonl (draw record), rec.jsonl.batch, run.out.
set -u
MIG=/home/luis/games/Terraria-port-decomp/terraria-migration
L=${1:?letter}; STATE=${2:?state}
RUN=$MIG/reports/tmp-8/ui-$STATE-$L
[ -e "$RUN" ] && { echo "exists: $RUN" >&2; exit 9; }
cp -a $MIG/reports/tmp-8/run-hud $RUN || exit 1
rm -rf $RUN/home $RUN/save $RUN/rec.jsonl $RUN/rec.jsonl.batch $RUN/run.out
mkdir -p $RUN/home $RUN/save
cp $MIG/reports/draw-probe/Terraria.exe $RUN/Terraria.exe
cp $MIG/reports/draw-probe/Terraria.pdb $RUN/Terraria.pdb 2>/dev/null
cd $RUN
env -u DISPLAY -u WAYLAND_DISPLAY SDL_VIDEODRIVER=offscreen SDL_AUDIODRIVER=dummy MONO_IOMAP=all LD_LIBRARY_PATH=$RUN/lib64 HOME=$RUN/home \
  UI_RECORD=1 UI_STATE=$STATE DRAW_RECORD=$RUN/rec.jsonl timeout 900 ./Terraria.bin.x86_64 Terraria.exe > $RUN/run.out 2>&1
echo "exit=$?"
grep '\[ui-record\]' $RUN/run.out | head -40
