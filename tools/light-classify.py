#!/usr/bin/env python3
"""Plan 69, 7g6: exact per-name compare of two LIGHT_RECORD logs (vanilla, port), site names ignored.

usage: light-classify.py VANILLA.tsv PORT.tsv
Per name (npc:N, proj:N, item:N, ...) the two logs are compared tick by tick as multisets of (x, y, r, g, b). EQUAL: every
tick agrees. Otherwise the first differing tick is classified: `port-only` / `vanilla-only` (only one side has calls at that
tick), `position` (the tiles differ), `count` (same tiles, other number of calls), `colour` (same tiles and counts).
Prints the full list (name, status, calls on each side, first differing tick, equal calls before it) and the totals.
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

def key(c):
    k, _, n = c.partition(":")
    return (k, int(n) if n else -1)

v, p = load(sys.argv[1]), load(sys.argv[2])
cnt = collections.Counter()
rows = []
for n in sorted(set(v) | set(p), key=key):
    tv, tp = v.get(n, {}), p.get(n, {})
    ticks = sorted(set(tv) | set(tp))
    cv = sum(sum(c.values()) for c in tv.values())
    cp = sum(sum(c.values()) for c in tp.values())
    f = next((t for t in ticks if tv.get(t, collections.Counter()) != tp.get(t, collections.Counter())), None)
    if f is None:
        st, extra = "EQUAL", ""
    else:
        a = tv.get(f, collections.Counter()); b = tp.get(f, collections.Counter())
        eq = sum(sum(tv[t].values()) for t in ticks if t < f and t in tv)
        pa = {(k[0], k[1]) for k in a}; pb = {(k[0], k[1]) for k in b}
        st = "port-only" if not a else "vanilla-only" if not b else "position" if pa != pb else "count" if sum(a.values()) != sum(b.values()) else "colour"
        extra = "first diff tick %d after %d equal calls" % (f, eq)
    cnt[st] += 1
    rows.append((n, st, cv, cp, extra))
print("%-10s %-12s %8s %8s  %s" % ("name", "status", "vanilla", "port", "first difference"))
for r in rows:
    print("%-10s %-12s %8d %8d  %s" % r)
byk = collections.defaultdict(collections.Counter)
for n, st, cv, cp, _ in rows:
    byk[n.partition(":")[0]][st] += 1
    byk[n.partition(":")[0]]["v_calls"] += cv
    byk[n.partition(":")[0]]["p_calls"] += cp
print()
for k in sorted(byk):
    c = byk[k]
    print("class %-6s names %3d: EQUAL %d, other %d (%s); calls vanilla %d port %d" % (
        k, sum(v for s, v in c.items() if s not in ("v_calls", "p_calls")), c["EQUAL"],
        sum(v for s, v in c.items() if s not in ("v_calls", "p_calls", "EQUAL")),
        ", ".join("%s %d" % (s, v) for s, v in sorted(c.items()) if s not in ("v_calls", "p_calls", "EQUAL")), c["v_calls"], c["p_calls"]))
print("total", dict(cnt))
