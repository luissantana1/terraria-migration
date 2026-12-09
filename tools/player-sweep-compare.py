#!/usr/bin/env python3
"""Plan 69 (7e1): the player sweep's gates. Usage:
  player-sweep-compare.py <log V1> <record V1> <log V2> <record V2> <layers-dump> [--json OUT]

1. The two vanilla runs (`player-sweep-<label>.log` and `player-record-<label>.jsonl`) must be byte-identical.
2. The layer order: `<layers-dump>` is the output of `player_sweep_check --layers` (the Rust registry, one line per layer:
   `<list> <index> <id> | <call> | <cond>`). It must equal the order generated from the pristine source
   (`tools/player-layer-order.json`, written by `tools/gen-player-layer-order.py`), entry by entry: list, index, id, call, cond.
3. The census (the checker's output) is written in the JSON when --json is given.

Exit 0 only when all gates pass.
"""
import filecmp
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def short_ids(rows):
    """The ids the Rust registry gives: the short call name, numbered from 1 when the call repeats."""
    total = {}
    for r in rows:
        total[r["call"]] = total.get(r["call"], 0) + 1
    seen = {}
    out = []
    for r in rows:
        short = r["call"].split(".", 1)[1]
        seen[r["call"]] = seen.get(r["call"], 0) + 1
        out.append(short + ("#%d" % seen[r["call"]] if total[r["call"]] > 1 else ""))
    return out


def main(argv):
    if len(argv) < 5:
        print(__doc__)
        return 2
    log1, rec1, log2, rec2, dump = argv[:5]
    json_out = argv[argv.index("--json") + 1] if "--json" in argv else None
    gates = {}
    gates["logs_identical"] = filecmp.cmp(log1, log2, shallow=False)
    gates["records_identical"] = filecmp.cmp(rec1, rec2, shallow=False)

    table = json.load(open(os.path.join(ROOT, "tools/player-layer-order.json"), encoding="utf-8"))
    generated = []
    for name, key in (("main", "main"), ("head", "head")):
        rows = table[key]
        ids = short_ids(rows)
        for i, (r, idv) in enumerate(zip(rows, ids)):
            generated.append((name, i, idv, r["call"], r["cond"]))
    rust = []
    for line in open(dump, encoding="utf-8"):
        line = line.strip()
        if not line:
            continue
        head, call, cond = [p.strip() for p in line.split("|")]
        name, idx, idv = head.split(" ", 2)
        rust.append((name, int(idx), idv, call, cond))
    mismatch = [(g, r) for g, r in zip(generated, rust) if g != r]
    gates["layer_order_equal"] = (len(generated) == len(rust) and not mismatch)
    gates["layer_count"] = [len([g for g in generated if g[0] == "main"]), len([g for g in generated if g[0] == "head"])]

    ok = gates["logs_identical"] and gates["records_identical"] and gates["layer_order_equal"]
    for k, v in gates.items():
        print("%s: %s" % (k, v))
    if mismatch:
        print("first mismatch: generated=%s rust=%s" % mismatch[0])
    print("PASS" if ok else "FAIL")
    if json_out:
        with open(json_out, "w", encoding="utf-8") as f:
            json.dump({"gates": gates, "pass": ok}, f, indent=1)
            f.write("\n")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
