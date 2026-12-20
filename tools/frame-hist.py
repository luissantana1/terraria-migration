#!/usr/bin/env python3
"""Histograms of a TRS_FRAME_CSV file (plan 72, round 9, choppy movement): frame time, host ticks per frame, camera step.
usage: tools/frame-hist.py frames.csv [skip_frames]   (skip the first frames: startup)"""
import csv, sys, collections

rows = list(csv.DictReader(open(sys.argv[1])))
skip = int(sys.argv[2]) if len(sys.argv) > 2 else 120
rows = [r for r in rows if int(r["frame"]) > skip and float(r["dt_ms"]) > 0]
print(f"{len(rows)} frames after skipping {skip}")
def hist(name, vals, edges):
    c = collections.Counter()
    for v in vals:
        for i, e in enumerate(edges):
            if v < e:
                c[i] += 1
                break
        else:
            c[len(edges)] += 1
    print(name)
    lo = None
    for i in range(len(edges) + 1):
        label = f"< {edges[i]}" if i < len(edges) else f">= {edges[-1]}"
        print(f"  {label:>10}: {c[i]:6d} {'#' * min(60, c[i] * 60 // max(1, len(vals)))}")
dts = [float(r["dt_ms"]) for r in rows]
hist("frame time (ms)", dts, [8, 15, 16, 17, 18, 20, 25, 33, 50, 100])
ticks = collections.Counter(int(r["ticks"]) for r in rows)
print("host ticks consumed per frame:", dict(sorted(ticks.items())))
waits = [float(r["tick_wait_ms"]) for r in rows]
hist("host tick request wait (ms)", waits, [1, 2, 4, 8, 12, 16, 33, 100])
rend = [float(r["render_ms"]) for r in rows]
hist("render call (ms)", rend, [1, 2, 4, 8, 12, 16, 33])
steps = []
for a, b in zip(rows, rows[1:]):
    steps.append(abs(float(b["cam_x"]) - float(a["cam_x"])))
moving = [s for s in steps if s > 0]
if moving:
    print("camera x step while moving: ", collections.Counter(round(s) for s in moving).most_common(8))
psteps = [abs(float(b["player_x"]) - float(a["player_x"])) for a, b in zip(rows, rows[1:])]
pm = [s for s in psteps if s > 0.01]
if pm:
    print("player x step while moving (rounded to 0.5):", collections.Counter(round(s * 2) / 2 for s in pm).most_common(8))
s = sorted(dts)
print(f"dt ms: mean {sum(dts)/len(dts):.2f} p50 {s[len(s)//2]:.2f} p99 {s[int(len(s)*0.99)]:.2f} max {s[-1]:.2f}")
