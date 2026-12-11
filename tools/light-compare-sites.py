#!/usr/bin/env python3
"""Plan 69, 7g6 s2: compare two LIGHT_RECORD logs (vanilla and port) by name.

A line is `L tick ctx site x y r g b` (csharp/common/PortDiag/LightRecorder.cs). The name of a light is its context
(`npc:83`, `proj:12`, `item:8`, `player`, `dust`, `gore:3`, `-`) and, for the vanilla side, the method that called
AddLight. Per context the table gives the calls of each log, the ticks with at least one call, and the distinct colours.
A context is MATCH when the port has the same distinct colours and its calls are within --ratio of vanilla's (presentation
runs at the end of the tick and on its own random stream, so exact counts can differ); MISSING when vanilla has calls and
the port has none; EXTRA when only the port has calls; DIFF otherwise.

usage: light-compare-sites.py VANILLA.tsv PORT.tsv [--ratio 0.25] [--tsv OUT]
"""
import sys, collections, argparse

def load(path):
    d = collections.defaultdict(lambda: {"calls": 0, "ticks": set(), "colors": set(), "sites": collections.Counter()})
    for line in open(path):
        f = line.rstrip("\n").split("\t")
        if len(f) < 9 or f[0] != "L":
            continue
        e = d[f[2]]
        e["calls"] += 1
        e["ticks"].add(int(f[1]))
        e["colors"].add((round(float(f[6]), 4), round(float(f[7]), 4), round(float(f[8]), 4)))
        e["sites"][f[3]] += 1
    return d

def kind(ctx):
    return ctx.split(":")[0]

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("vanilla"); ap.add_argument("port")
    ap.add_argument("--ratio", type=float, default=0.25)
    ap.add_argument("--tsv")
    a = ap.parse_args()
    v, p = load(a.vanilla), load(a.port)
    rows = []
    for ctx in sorted(set(v) | set(p), key=lambda c: (kind(c), int(c.split(":")[1]) if ":" in c else -1)):
        ev, ep = v.get(ctx), p.get(ctx)
        cv = ev["calls"] if ev else 0
        cp = ep["calls"] if ep else 0
        if cv and not cp: st = "MISSING"
        elif cp and not cv: st = "EXTRA"
        else:
            same_colors = ev["colors"] == ep["colors"]
            near = abs(cv - cp) <= a.ratio * max(cv, cp) + 2
            st = "MATCH" if same_colors and near else "DIFF"
        site = ev["sites"].most_common(1)[0][0] if ev else (ep["sites"].most_common(1)[0][0] if ep else "")
        rows.append((ctx, st, cv, cp, len(ev["ticks"]) if ev else 0, len(ep["ticks"]) if ep else 0, len(ev["colors"]) if ev else 0, len(ep["colors"]) if ep else 0, site))
    out = open(a.tsv, "w") if a.tsv else None
    print("%-12s %-8s %8s %8s %6s %6s %5s %5s  %s" % ("name", "status", "vanilla", "port", "vtick", "ptick", "vcol", "pcol", "vanilla site"))
    for r in rows:
        print("%-12s %-8s %8d %8d %6d %6d %5d %5d  %s" % r)
        if out: out.write("\t".join(map(str, r)) + "\n")
    summ = collections.defaultdict(lambda: collections.Counter())
    for r in rows:
        summ[kind(r[0])][r[1]] += 1
        summ[kind(r[0])]["v_calls"] += r[2]
        summ[kind(r[0])]["p_calls"] += r[3]
    print()
    for k, c in sorted(summ.items()):
        print("class %-7s names %3d: MATCH %d DIFF %d MISSING %d EXTRA %d; calls vanilla %d port %d" % (k, sum(c[s] for s in ("MATCH","DIFF","MISSING","EXTRA")), c["MATCH"], c["DIFF"], c["MISSING"], c["EXTRA"], c["v_calls"], c["p_calls"]))

main()
