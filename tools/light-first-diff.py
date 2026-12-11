#!/usr/bin/env python3
"""Plan 69, 7g6: per name, the first tick at which the call multisets of the vanilla and the port logs differ.

usage: light-first-diff.py VANILLA.tsv PORT.tsv [name ...]
For each name (context) prints: calls in common up to the first differing tick, that tick, and the two call lists there
(site, x, y, r, g, b). A name that agrees on every tick prints `EQUAL`.
"""
import sys, collections

def load(path):
    d = collections.defaultdict(lambda: collections.defaultdict(collections.Counter))
    for line in open(path):
        f = line.rstrip("\n").split("\t")
        if len(f) < 9 or f[0] != "L":
            continue
        d[f[2]][int(f[1])][(int(f[4]), int(f[5]), round(float(f[6]), 4), round(float(f[7]), 4), round(float(f[8]), 4))] += 1
    return d

def main():
    v, p = load(sys.argv[1]), load(sys.argv[2])
    names = sys.argv[3:] or sorted(set(v) | set(p))
    for n in names:
        tv, tp = v.get(n, {}), p.get(n, {})
        ticks = sorted(set(tv) | set(tp))
        first = None
        ok = 0
        for t in ticks:
            if tv.get(t, collections.Counter()) != tp.get(t, collections.Counter()):
                first = t
                break
            ok += sum(tv[t].values())
        if first is None:
            print("%-10s EQUAL (%d calls on %d ticks)" % (n, ok, len(ticks)))
            continue
        a = tv.get(first, collections.Counter()); b = tp.get(first, collections.Counter())
        print("%-10s first diff tick %d after %d equal calls; vanilla ticks %d port ticks %d" % (n, first, ok, len(tv), len(tp)))
        print("   only vanilla:", sorted((a - b).items())[:4])
        print("   only port   :", sorted((b - a).items())[:4])

main()
