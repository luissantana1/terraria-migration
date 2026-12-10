#!/usr/bin/env python3
"""Plan 69 (7d1): the port's projectile draw against vanilla for every projectile type the sweep dumped.

usage: proj-sweep-compare.py <sweep log> <DRAW_RECORD jsonl> <port output> [--second-log LOG --second-record REC] [--json OUT]

<sweep log>: the probe's stdout with PROJ_SWEEP_ALL=1 (`[draw-state] proj <type><s0|sm|sl|sa>`, `[sweep-throw]`).
<DRAW_RECORD jsonl>: vanilla's draws of the same run (marks `proj <type><state>`).
<port output>: `examples/proj_sweep_check` on the sweep log (a mark, a route line, the draws).

Per type (four draw states), the statuses:
- THROWS: vanilla threw in a setup or a draw (`[sweep-throw]`); not compared, listed with the exception.
- UNSTABLE: vanilla's record or draw-state lines of the type differ between the two runs (`--second-log`, `--second-record`).
- NO_PORT_PATH: the port routes a state to a per-type case it has not ported (`route` case / alpha_case, with the pristine
  line). Such a type is never PASS, even when vanilla happens to draw what the port draws (nothing, say).
- DRAW: the port's generic draw differs from vanilla's in a state (fields as tools/npc-draw-compare.py, with both scale
  components; the draw count too). The scale of a draw whose vanilla source rectangle has zero width or zero height is
  not compared (user decision, 2026-12-08: such a draw shows nothing; the checker's `dst / src` is 0 / 0 there).
- PASS: none of the above.
`--json` writes {"types", "passing", "status": {type: [statuses]}, "route": {type: "case:LINE" | "alpha_case:LINE" | "generic"}}.
"""
import importlib.util
import json
import os
import math
import re
import struct
import sys
from collections import Counter

HERE = os.path.dirname(os.path.abspath(__file__))
_spec = importlib.util.spec_from_file_location("ndc", os.path.join(HERE, "npc-draw-compare.py"))
ndc = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ndc)

STATES = ("s0", "sm", "sl", "sa", "sw", "sx")
FIELDS = ["tex", "src", "dst", "rot", "origin", "scale", "color", "fx", "blend", "shader"]  # 7g1 a2: the batch blend; 7g3 g item 3: the entity shader (dye id)


def read_sweep(path):
    types, throws, states = set(), {}, {}
    for line in open(path, encoding="utf-8"):
        line = line.rstrip("\n")
        if line.startswith("[proj-type] "):
            types.add(int(line.split()[1]))
        elif line.startswith("[draw-state] proj "):
            label = line.split()[2]
            states[label] = line
        elif line.startswith("[sweep-throw] type "):
            m = re.match(r"\[sweep-throw\] type (\d+) (.*)", line)
            throws.setdefault(int(m.group(1)), []).append(m.group(2))
            types.add(int(m.group(1)))
    return types, throws, states


# plan 69, 7g4 s5: the vertex strips (`{"strip":...}` rows, DrawRecorder.Strip in vanilla's record, strip_check's output in the
# port's): per mark, in call order, kept apart from the sprites (the sprite rows have a `seq` in vanilla's record).
PORT_STRIPS, REC_STRIPS = {}, {}


def strip_key(s):
    return (s["misc"], s["n"], s["v"], s["i"], json.dumps(s.get("u"), sort_keys=True))


def read_record_strips(path):
    strips, cur = {}, None
    for line in open(path, encoding="utf-8"):
        line = line.strip()
        if not line:
            continue
        row = json.loads(line)
        if "mark" in row:
            cur = row["mark"]
        elif "strip" in row and cur is not None:
            strips.setdefault(cur, []).append(row["strip"])
    return strips


def read_port(path):
    draws, routes, cur = {}, {}, None
    for line in open(path, encoding="utf-8"):
        line = line.strip()
        if not line:
            continue
        row = json.loads(line)
        if "mark" in row:
            cur = row["mark"]
            draws.setdefault(cur, [])
        elif "route" in row:
            routes[cur] = row
        elif "strip" in row:
            PORT_STRIPS.setdefault(cur, []).append(row["strip"])
        else:
            draws[cur].append(row)
    return draws, routes


def norm(row):
    return {
        "tex": row["tex"],
        "src": row["src"] if row.get("src") is not None else [0, 0, row["tex_size"][0], row["tex_size"][1]],
        "dst": row["dst"],
        "rot": row["rot"],
        "origin": row["origin"],
        "scale": row["scale"],
        "color": row["color"],
        "fx": row["fx"],
        # plan 69, 7g1 a1: the batch blend the recorder tagged (`unset` only in records from before a1)
        "blend": row.get("blend", "unset"),
        # plan 69, 7g3 g item 3: the entity shader (the dye id of the draw; 0 when none; the port reports its rule per row)
        "shader": row.get("shader", 0),
    }


def f32(v):
    return struct.unpack("<f", struct.pack("<f", v))[0]


def same(a, b):
    if isinstance(a, list):
        return len(a) == len(b) and all(same(x, y) for x, y in zip(a, b))
    num = (int, float)
    if isinstance(a, num) and isinstance(b, num) and not isinstance(a, bool) and not isinstance(b, bool) and a != b:
        # Plan 69 (7d3c): both sides print float32 values (vanilla with 9 digits, the port with the shortest round-trip
        # form), so the same float32 can print differently past the absolute tolerance when it is large (10798.4072 and
        # 10798.407), and the checker's per-axis scale (`dst / src`) can be one float32 step off the drawn value; a
        # difference of up to two float32 steps (2^-22 relative) is the same value. NaN equals NaN only when both sides draw NaN (vanilla's spear extension
        # with an owner whose `itemAnimationMax` is 0).
        if math.isnan(a) or math.isnan(b):
            return math.isnan(a) and math.isnan(b)
        return abs(a - b) <= ndc.CLOSE or abs(f32(float(a)) - f32(float(b))) <= 2.0 ** -22 * max(abs(a), abs(b))
    return a == b


def zero_extent(src):
    """True when a source rectangle `[x, y, w, h]` has zero width or zero height."""
    return src is not None and len(src) == 4 and (src[2] == 0 or src[3] == 0)


def main(argv):
    args = list(argv)
    opts = {}
    for k in ("--json", "--second-log", "--second-record"):
        if k in args:
            i = args.index(k); opts[k] = args[i + 1]; del args[i:i + 2]
    sweep_log, record_path, port_path = args
    types, throws, states = read_sweep(sweep_log)
    record = ndc.read_record(record_path)
    REC_STRIPS.update(read_record_strips(record_path))
    port, routes = read_port(port_path)
    unstable = set()
    if "--second-log" in opts and "--second-record" in opts:
        _t2, _th2, states2 = read_sweep(opts["--second-log"])
        record2 = ndc.read_record(opts["--second-record"])
        for t in types:
            for s in STATES:
                label = "%d%s" % (t, s)
                mark = "proj " + label
                if states.get(label) != states2.get(label) or record.get(mark) != record2.get(mark):
                    unstable.add(t)
    rows, counts, passing, route_of = [], Counter(), [], {}
    for t in sorted(types):
        status, notes = set(), []
        if t in unstable:
            status.add("UNSTABLE")
            notes.append("vanilla differs between two runs")
        if t in throws:
            status.add("THROWS")
            notes.append("; ".join(sorted(set(re.sub(r" at .*", "", x) for x in throws[t]))))
        bad = 0
        bad_fields = Counter()  # plan 69, 7g3 g item 3: the fields of the draw mismatches, named in the note
        type_routes = set()
        for s in STATES:
            mark = "proj %d%s" % (t, s)
            r = routes.get(mark)
            if r is None:
                continue
            type_routes.add("generic" if r["route"] == "generic" else "%s:%d" % (r["route"], r["line"]))
            if r["route"] != "generic":
                continue
            want = record.get(mark, [])
            got = port.get(mark, [])
            bad += abs(len(want) - len(got))
            ws, gs = REC_STRIPS.get(mark, []), PORT_STRIPS.get(mark, [])
            bad += abs(len(ws) - len(gs))
            for a, b in zip(ws, gs):
                if strip_key(a) != strip_key(b):
                    bad += 1
                    bad_fields["strip"] += 1
            for w, g in zip(want, got):
                w, g = norm(w), g
                for f in FIELDS:
                    if f == "scale" and zero_extent(w["src"]):
                        # Decided by the user (2026-12-08, plan 69 7d5a follow-up): a source rectangle with zero width or
                        # zero height draws nothing, whatever the scale, and the checker's per-axis scale (`dst / src`) is
                        # 0 / 0 there; the scale of such a draw is not compared. Every other field still is (the source
                        # rectangle itself included, so both sides must draw the same zero-extent rectangle).
                        continue
                    if not same(w[f], g[f]):
                        bad += 1
                        bad_fields[f] += 1
        # plan 69, 7g1 a2: the vanilla blends that are not alpha are listed here, whatever the port draws (not hidden)
        blends = Counter()
        for s in STATES:
            for w in record.get("proj %d%s" % (t, s), []):
                blends[w.get("blend", "unset")] += 1
        odd = {k: v for k, v in blends.items() if k != "alpha"}
        if odd:
            notes.append("vanilla blend " + ", ".join("%s x%d" % (k, v) for k, v in sorted(odd.items())))
        route = sorted(type_routes)[0] if type_routes else "none"
        route_of[t] = route
        if any(x != "generic" for x in type_routes):
            status.add("NO_PORT_PATH")
            notes.append("route " + ",".join(sorted(x for x in type_routes if x != "generic")))
        if bad:
            status.add("DRAW")
            notes.append("draw mismatches %d (%s)" % (bad, ", ".join("%s %d" % (k, v) for k, v in sorted(bad_fields.items()))))
        if not type_routes and t not in throws:
            status.add("NO_PORT_PATH")
            notes.append("no state reached the port")
        if not status:
            status.add("PASS")
            passing.append(t)
        for s in status:
            counts[s] += 1
        rows.append((t, sorted(status), "; ".join(notes)))
    print("%-5s %-22s %s" % ("type", "status", "notes"))
    for t, status, note in rows:
        if status != ["PASS"]:
            print("%-5d %-22s %s" % (t, ",".join(status), note))
    full = {k: counts.get(k, 0) for k in ("PASS", "DRAW", "NO_PORT_PATH", "THROWS", "UNSTABLE")}
    print("types %d; PASS %d; counts %s" % (len(rows), len(passing), full))
    if "--json" in opts:
        with open(opts["--json"], "w", encoding="utf-8") as f:
            json.dump({"types": len(rows), "passing": passing, "status": {str(t): s for t, s, _ in rows},
                       "route": {str(t): route_of[t] for t, _, _ in rows}}, f, indent=1)
            f.write("\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
