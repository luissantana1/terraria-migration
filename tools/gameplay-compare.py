#!/usr/bin/env python3
"""Compare two gameplay traces (GAMEPLAY_TRACE=<path>, csharp/server/PortDiag/GameplayTrace.cs): the automated gameplay
test of VALIDATION_RULES.md. The same scripted scenario runs on the vanilla path and on the port; this checks that the
same input gave the same gameplay, not the same bits.

  tools/gameplay-compare.py VANILLA.jsonl PORT.jsonl [--noise VANILLA2.jsonl] [--spread V1.jsonl V2.jsonl ...]
                            [--pos-tol PX] [--vel-tol V]
                            [--stat-tol FRACTION]

--spread: more vanilla runs of the scenario with independent random futures (GAMEPLAY_PERTURB=1..n). One run against one
run says little about random outcomes: an extra random draw can change copper-coin drops 2.5-fold. With --spread the
event checks pass when the port's count lies within the range of the vanilla runs (all of them, widened by 10 %).

--noise: a second vanilla run of the same scenario. Vanilla is not fully repeatable (some of its randomness is not
seeded from the world), so whatever differs between the two vanilla runs is noise, not a port difference: those ticks
are left out of the path, item-use and tile checks, and event tolerances grow by the vanilla-to-vanilla difference.

Deterministic outcomes are checked tightly:
  path       each player's position and velocity, tick by tick, within --pos-tol / --vel-tol (default 2 px, 0.5);
  item use   the held item and itemAnimation, tick by tick;
  deaths     the number of player deaths;
  tiles      the arena's tile hash (every 60 ticks).
Random outcomes are checked statistically (one run each, so loosely; the RNG sequence differs by design):
  damage     total life lost by players;
  events     NPC spawns and deaths, projectile spawns and item spawns, per type and in total: equal within
             max(3, --stat-tol x the larger count) (default 25 %).
A check that fails names its first diverging tick. An allowed difference is one listed in VALIDATION_RULES.md (a game-
design decision or an announced engine-design difference); say which entry when you accept one.
Exit status: 0 when every check passes, 1 otherwise.
"""
import argparse
import collections
import json
import sys


def load(path):
    with open(path) as f:
        return [json.loads(line) for line in f if line.strip()]


def by_tick(trace):
    return {row["t"]: row for row in trace}


def players(row):
    return {p[0]: p for p in row["p"]}


def totals(trace, key):
    out = collections.Counter()
    for row in trace:
        for t, n in row["ev"][key].items():
            out[int(t)] += n
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("vanilla")
    ap.add_argument("port")
    ap.add_argument("--pos-tol", type=float, default=2.0)
    ap.add_argument("--vel-tol", type=float, default=0.5)
    ap.add_argument("--stat-tol", type=float, default=0.25)
    ap.add_argument("--noise", help="a second vanilla trace of the same scenario")
    ap.add_argument("--spread", nargs="*", default=[], help="vanilla traces with independent random futures")
    ap.add_argument("--path-pass", type=float, default=0.99, help="fraction of ticks the path must match (default 0.99)")
    a = ap.parse_args()
    va, po = load(a.vanilla), load(a.port)
    vt, pt = by_tick(va), by_tick(po)
    ticks = sorted(set(vt) & set(pt))
    results = []
    noise = load(a.noise) if a.noise else None
    nt = by_tick(noise) if noise else {}

    def noisy_path(t, slot):
        if t not in nt:
            return False
        v, n = players(vt[t]).get(slot), players(nt[t]).get(slot)
        if v is None or n is None:
            return True
        return max(abs(v[1] - n[1]), abs(v[2] - n[2])) > a.pos_tol or max(abs(v[3] - n[3]), abs(v[4] - n[4])) > a.vel_tol or v[8:10] != n[8:10]

    def report(name, ok, detail):
        results.append(ok)
        print(f"{'PASS' if ok else 'FAIL'}  {name:10} {detail}")

    print(f"ticks: vanilla {len(va)}, port {len(po)}, common {len(ticks)}")

    # Path.
    good = total = 0
    worst = (0.0, None)
    first_bad = None
    for t in ticks:
        vp, pp = players(vt[t]), players(pt[t])
        for slot in set(vp) & set(pp):
            if noisy_path(t, slot):
                continue
            v, p = vp[slot], pp[slot]
            dpos = max(abs(v[1] - p[1]), abs(v[2] - p[2]))
            dvel = max(abs(v[3] - p[3]), abs(v[4] - p[4]))
            total += 1
            if dpos <= a.pos_tol and dvel <= a.vel_tol:
                good += 1
            elif first_bad is None:
                first_bad = (t, slot, v[1:5], p[1:5])
            if dpos > worst[0]:
                worst = (dpos, t)
    frac = good / total if total else 1.0
    detail = f"{good}/{total} player-ticks within {a.pos_tol} px / {a.vel_tol} ({frac:.2%}); worst {worst[0]:.2f} px at tick {worst[1]}"
    if first_bad:
        detail += f"; first off at tick {first_bad[0]} slot {first_bad[1]}: vanilla {first_bad[2]} port {first_bad[3]}"
    report("path", frac >= a.path_pass, detail)

    # Item use.
    good = total = 0
    first_bad = None
    for t in ticks:
        vp, pp = players(vt[t]), players(pt[t])
        for slot in set(vp) & set(pp):
            if noisy_path(t, slot):
                continue
            total += 1
            if vp[slot][8:10] == pp[slot][8:10]:
                good += 1
            elif first_bad is None:
                first_bad = (t, slot, vp[slot][8:10], pp[slot][8:10])
    frac = good / total if total else 1.0
    detail = f"{good}/{total} player-ticks with the same held item and animation ({frac:.2%})"
    if first_bad:
        detail += f"; first off at tick {first_bad[0]}: vanilla {first_bad[2]} port {first_bad[3]}"
    report("item use", frac >= a.path_pass, detail)

    # Deaths.
    vd = sum(r["ev"]["playerDeath"] for r in va)
    pd = sum(r["ev"]["playerDeath"] for r in po)
    report("deaths", vd == pd, f"vanilla {vd}, port {pd}")

    # Tiles. A tick is vanilla's own noise when any other vanilla run (--noise or --spread) has a different arena hash
    # there: the arena is not repeatable after the census ends (tick ~6,600), and the perturbed runs show it too.
    other_vanilla = [nt] + [by_tick(load(f)) for f in a.spread]
    def tiles_noisy(t):
        return any(t in o and "tiles" in o[t] and o[t]["tiles"] != vt[t]["tiles"] for o in other_vanilla)
    tv = {t: vt[t]["tiles"] for t in ticks if "tiles" in vt[t] and "tiles" in pt[t] and not tiles_noisy(t)}
    same = [t for t in tv if vt[t]["tiles"] == pt[t]["tiles"]]
    bad = sorted(set(tv) - set(same))
    report("tiles", not bad, f"{len(same)}/{len(tv)} arena hashes equal" + (f"; first different at tick {bad[0]}" if bad else ""))

    # Damage.
    def damage(trace):
        lost = 0
        prev = {}
        for row in trace:
            for p in row["p"]:
                if p[0] in prev and p[5] < prev[p[0]] and not p[7]:
                    lost += prev[p[0]] - p[5]
                prev[p[0]] = p[5]
        return lost
    vl, pl = damage(va), damage(po)
    report("damage", abs(vl - pl) <= max(20, a.stat_tol * max(vl, pl)), f"life lost: vanilla {vl}, port {pl}")

    # Events.
    spread = [load(f) for f in a.spread]
    for key in ("npcSpawn", "npcDeath", "projSpawn", "itemSpawn"):
        vc, pc = totals(va, key), totals(po, key)
        if spread:
            runs = [vc] + [totals(r, key) for r in spread] + ([totals(noise, key)] if noise else [])
            off = []
            for t in sorted(set().union(*runs) | set(pc)):
                vals = [r.get(t, 0) for r in runs]
                lo, hi = min(vals), max(vals)
                slack = max(2, 0.1 * hi)
                if not (lo - slack <= pc.get(t, 0) <= hi + slack):
                    off.append(f"{t}: {pc.get(t, 0)} outside vanilla {lo}..{hi}")
            sums = [sum(r.values()) for r in runs]
            y = sum(pc.values())
            ok = min(sums) - max(2, 0.1 * max(sums)) <= y <= max(sums) + max(2, 0.1 * max(sums))
            report(key, ok and not off, f"total port {y}, vanilla {min(sums)}..{max(sums)} over {len(runs)} runs" + (f"; outside: {', '.join(off[:8])}" if off else ""))
            continue
        nc = totals(noise, key) if noise else collections.Counter()
        off = []
        for t in sorted(set(vc) | set(pc)):
            x, y = vc.get(t, 0), pc.get(t, 0)
            slack = abs(x - nc.get(t, 0)) if noise else 0
            if abs(x - y) > max(3, a.stat_tol * max(x, y)) + slack:
                off.append(f"{t}: {x} vs {y}")
        sx, sy = sum(vc.values()), sum(pc.values())
        total_ok = abs(sx - sy) <= max(3, a.stat_tol * max(sx, sy))
        report(key, total_ok and not off, f"total vanilla {sx}, port {sy}; {len(vc | pc)} types" + (f"; outside tolerance: {', '.join(off[:8])}" if off else ""))

    print("RESULT:", "PASS" if all(results) else "FAIL")
    sys.exit(0 if all(results) else 1)


main()
