#!/usr/bin/env python3
"""Plan 69, 7g4 s3: the port's vertex strips against vanilla's strip draws, per projectile type.

usage: strip-compare.py <vanilla DRAW_RECORD jsonl> <port output of examples/strip_check> [--json OUT]

Vanilla's rows: `{"strip":{"misc","u","n","v","i"}}` (DrawRecorder.Strip, from VertexStrip.DrawTrail) after the mark
`proj <type><state>`. The port's output has the same marks and strip rows without `u` (the uniforms are 7g4 s4's).
Per state the comparison is exact: the misc pass name, the uniforms `u` (colour, secondary colour, saturation, opacity,
shader-specific data), the vertex count, every vertex (position, colour, texture coordinate as IEEE bits) and the index list. Per type: PASS when all its states are equal and it has at least one
strip; MISMATCH otherwise; NO_VANILLA when the port has a strip the record does not (or the reverse).
"""
import json
import re
import sys
from collections import defaultdict


def read_vanilla(path):
    strips, mark = defaultdict(list), None
    for line in open(path, encoding="utf-8"):
        line = line.strip()
        if not line:
            continue
        row = json.loads(line)
        if "mark" in row:
            mark = row["mark"]
        elif "strip" in row and mark is not None:
            s = row["strip"]
            strips[mark].append((s["misc"], s["n"], s["v"], s["i"], json.dumps(s.get("u"), sort_keys=True)))
    return strips


def read_port(path):
    strips, mark = defaultdict(list), None
    for line in open(path, encoding="utf-8"):
        line = line.strip()
        if not line:
            continue
        row = json.loads(line)
        if "mark" in row:
            mark = row["mark"]
        elif "strip" in row and mark is not None:
            s = row["strip"]
            strips[mark].append((s["misc"], s["n"], s["v"], s["i"], json.dumps(s.get("u"), sort_keys=True)))
    return strips


def first_diff(a, b):
    """A short description of the first difference between two strips (misc, n, v, i)."""
    if a[0] != b[0]:
        return "misc %s vs %s" % (a[0], b[0])
    if a[1] != b[1]:
        return "n %d vs %d" % (a[1], b[1])
    for k, (x, y) in enumerate(zip(a[2], b[2])):
        if x != y:
            return "vertex %d: vanilla %s port %s" % (k, x, y)
    if a[3] != b[3]:
        return "indices differ (%d vs %d)" % (len(a[3]), len(b[3]))
    if a[4] != b[4]:
        return "uniforms: vanilla %s port %s" % (a[4], b[4])
    return None


def main():
    args = sys.argv[1:]
    out_json = None
    if "--json" in args:
        i = args.index("--json")
        out_json = args[i + 1]
        del args[i:i + 2]
    van = read_vanilla(args[0])
    port = read_port(args[1])
    per_type = defaultdict(lambda: {"states": 0, "strips": 0, "status": "PASS", "detail": []})
    marks = sorted(set(van) | set(port), key=lambda m: (int(re.search(r"proj (\d+)", m).group(1)), m))
    for m in marks:
        t = int(re.search(r"proj (\d+)", m).group(1))
        rec = per_type[t]
        if not van.get(m) and not port.get(m):
            continue
        rec["states"] += 1
        vs, ps = van.get(m, []), port.get(m, [])
        if not vs and not ps:
            continue
        if len(vs) != len(ps):
            rec["status"] = "NO_VANILLA" if not vs else "MISMATCH"
            rec["detail"].append("%s: %d vanilla strips, %d port strips" % (m, len(vs), len(ps)))
            continue
        for k, (a, b) in enumerate(zip(vs, ps)):
            rec["strips"] += 1
            d = first_diff(a, b)
            if d is not None:
                rec["status"] = "MISMATCH"
                rec["detail"].append("%s strip %d: %s" % (m, k, d))
    passing = [t for t, r in per_type.items() if r["status"] == "PASS" and r["strips"] > 0]
    for t in sorted(per_type):
        r = per_type[t]
        print("type %d states %d strips %d %s%s" % (t, r["states"], r["strips"], r["status"], (" " + r["detail"][0]) if r["detail"] else ""))
    print("types %d; PASS %d (%s)" % (len(per_type), len(passing), " ".join(str(t) for t in sorted(passing))))
    if out_json:
        with open(out_json, "w", encoding="utf-8") as f:
            json.dump({"pass": sorted(passing), "types": {str(t): {"status": r["status"], "states": r["states"], "strips": r["strips"], "detail": r["detail"]} for t, r in sorted(per_type.items())}}, f, indent=1)


if __name__ == "__main__":
    main()
