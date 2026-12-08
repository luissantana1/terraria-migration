#!/usr/bin/env python3
"""Plan 69 (7d1): census of the projectile draw. Read only.

usage: gen-proj-port-status.py <sweep log> [--status tools/proj-sweep-status.json] [--list] [--groups]

Vanilla side: every projectile type of the sweep (`[proj-type]` lines of a PROJ_SWEEP_ALL run: the SetDefaults `aiStyle`,
`bobber`, `DespawnItemIcon`), and the unported per-type cases of `Main.DrawProjDirect` and `Projectile.GetAlpha` as
tools/gen-proj-draw-tables.py parses them (the same parse the port's `draw_case` / `alpha_case` are generated from). A
type "draws generic" when it can take no draw case and no GetAlpha case; otherwise its draw goes through the cases listed.
The cases are grouped by the sub-steps of plan 69's 7d table (by the pristine line of the case):
  7d5a 28421-29599, 7d5b 29600-30698, 7d4 30699-31747, 7d3a 31748-33039, 7d3b 33040-34399, 7d3c 34400-35770;
  the sword switch of 28655-28700 (the `DrawProj_*` swings) is 7d6; GetAlpha cases are their own group.
Since 7d3c the walk stops at a ported terminal case (`gpdt.reachable_draw_cases`), as the generated dispatch does.
Port side (with --status): the sweep's statuses (PASS, ...).
"""
import importlib.util
import json
import os
import re
import sys
from collections import Counter, defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
_spec = importlib.util.spec_from_file_location("gpdt", os.path.join(HERE, "gen-proj-draw-tables.py"))
gpdt = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(gpdt)

GROUPS = [("7d6", 28655, 28700), ("7d5a", 28421, 29599), ("7d5b", 29600, 30698), ("7d4", 30699, 31747),
          ("7d3a", 31748, 33039), ("7d3b", 33040, 34399), ("7d3c", 34400, 35770)]


def group_of(line):
    for name, a, b in GROUPS:
        if a <= line <= b:
            return name
    return "?"


def read_types(path):
    types = {}
    for line in open(path, encoding="utf-8"):
        if line.startswith("[proj-type] "):
            parts = line.split()
            t = int(parts[1])
            kv = dict(p.split("=", 1) for p in parts[2:] if "=" in p)
            types[t] = kv
    return types


def main(argv):
    args = list(argv)
    status = None
    if "--status" in args:
        i = args.index("--status"); status = json.load(open(args[i + 1], encoding="utf-8")); del args[i:i + 2]
    show_list = "--list" in args
    show_groups = "--groups" in args
    args = [a for a in args if not a.startswith("--")]
    types = read_types(args[0])
    _count, sets, despawn = gpdt.id_sets()
    sets = {k: set(v) for k, v in sets.items()}
    dcases = gpdt.draw_cases()
    acases = gpdt.alpha_cases()
    rows = {}
    for t, kv in sorted(types.items()):
        facts = {"type": t, "ai": int(kv["aiStyle"]), "bobber": kv["bobber"] == "1", "sets": sets, "despawn": despawn.get(t, 0)}
        # Plan 69 (7d3c): the walk of the generated dispatch, which stops at a ported terminal case.
        d = gpdt.reachable_draw_cases(facts)
        a = [ln for ln, tree in acases if gpdt.ev(tree, facts) is not False]
        rows[t] = (d, a)
    generic = [t for t, (d, a) in rows.items() if not d and not a]
    alpha_only = [t for t, (d, a) in rows.items() if not d and a]
    first_group = Counter()
    any_group = defaultdict(set)
    for t, (d, a) in rows.items():
        if d:
            first_group[group_of(d[0])] += 1
        for ln in d:
            any_group[group_of(ln)].add(t)
        if a:
            any_group["GetAlpha"].add(t)
    case_types = defaultdict(set)
    for t, (d, a) in rows.items():
        for ln in d:
            case_types[ln].add(t)
    print("types %d" % len(rows))
    print("draw generic (no draw case, no GetAlpha case): %d" % len(generic))
    print("no draw case but a GetAlpha case: %d" % len(alpha_only))
    print("with a draw case: %d" % sum(1 for d, _ in rows.values() if d))
    print("draw cases in the source: %d (reached by a swept type: %d); GetAlpha cases: %d" % (
        len(dcases), len(case_types), len(acases)))
    print("first draw case, by sub-step: %s" % dict(sorted(first_group.items())))
    print("types with any case in the sub-step: %s" % {k: len(v) for k, v in sorted(any_group.items())})
    print("cases per sub-step (source): %s" % dict(sorted(Counter(group_of(ln) for ln, _ in dcases).items())))
    if status:
        st = Counter()
        for t, s in status["status"].items():
            for x in s:
                st[x] += 1
        print("sweep statuses: %s" % dict(sorted(st.items())))
        passing = set(status["passing"])
        print("generic types that PASS: %d of %d" % (len(passing & set(generic)), len(generic)))
    if show_groups:
        for name in [g[0] for g in GROUPS] + ["GetAlpha"]:
            ts = sorted(any_group.get(name, ()))
            print("%s (%d): %s" % (name, len(ts), " ".join(map(str, ts))))
        print("generic (%d): %s" % (len(generic), " ".join(map(str, generic))))
    if show_list:
        for t, (d, a) in rows.items():
            print("%d aiStyle=%s draw=%s alpha=%s" % (t, types[t]["aiStyle"], ",".join(map(str, d)) or "-", ",".join(map(str, a)) or "-"))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
