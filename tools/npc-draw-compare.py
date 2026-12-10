#!/usr/bin/env python3
"""Plan 69 (7c part 3 step 3a): compare the port's generic NPC draw with vanilla's DRAW_RECORD, draw by draw.

usage: npc-draw-compare.py <DRAW_RECORD jsonl> <port output (npc_draw_check stdout)> [marks...]

Both sides hold the same NPC state (the probe's [draw-state] lines, read by the port's example). Compared per draw, in
call order: the texture (Images/NPC_<type>), the source rectangle, the position (where the origin lands), the rotation,
the origin, the scale, the colour (bytes) and the effects (SpriteEffects). Prints the mismatches per field and the
count of draws per side. A missing or extra draw counts as a mismatch of the draw list.
"""
import json
import sys

FIELDS = ["tex", "src", "dst", "rot", "origin", "scale", "color", "fx", "blend", "shader"]  # 7g1 a2: the batch blend; 7g3 g item 3: the entity shader
CLOSE = 1e-4


def read_record(path):
    marks = {}
    cur = None
    for line in open(path, encoding="utf-8"):
        line = line.strip()
        if not line:
            continue
        row = json.loads(line)
        if "mark" in row:
            cur = row["mark"]
            marks.setdefault(cur, [])
        elif cur is not None and "seq" in row:
            marks[cur].append(row)
    return marks


def read_port(path):
    marks = {}
    cur = None
    skipped = set()
    for line in open(path, encoding="utf-8"):
        line = line.strip()
        if not line:
            continue
        row = json.loads(line)
        if "skip" in row:
            skipped.add(row["skip"])
            continue
        if "mark" in row:
            cur = row["mark"]
            marks.setdefault(cur, [])
        else:
            marks[cur].append(row)
    return marks, skipped


def same(field, a, b):
    if field == "tex":
        return a == (b if isinstance(b, str) else "Images/NPC_%d" % b)
    if isinstance(a, list):
        return len(a) == len(b) and all(abs(x - y) <= CLOSE for x, y in zip(a, b))
    if isinstance(a, float) or isinstance(b, float):
        return abs(a - b) <= CLOSE
    return a == b


def norm(row, side):
    if side == "record":
        return {
            "tex": row["tex"],
            # A null source rectangle is the whole texture (SpriteBatch.Draw with `null`).
            "src": row["src"] if row["src"] is not None else [0, 0, row["tex_size"][0], row["tex_size"][1]],
            "dst": row["dst"],
            "rot": row["rot"],
            "origin": row["origin"],
            "scale": row["scale"][0],
            "color": row["color"],
            "fx": row["fx"],
            # plan 69, 7g1 a1: the batch blend the recorder tagged (`unset` only in records from before a1)
            "blend": row.get("blend", "unset"),
            # plan 69, 7g3 g item 3: the entity shader (0 for every NPC draw in the sweep: no NPC dye state)
            "shader": row.get("shader", 0),
        }
    return {
        "tex": row["tex_type"],
        "src": row["src"],
        "dst": row["dst"],
        "rot": row["rot"],
        "origin": row["origin"],
        "scale": row["scale"],
        "color": row["color"],
        "fx": row["fx"],
        "blend": row["blend"],
        "shader": row.get("shader", 0),
    }


def main():
    record = read_record(sys.argv[1])
    port, skipped = read_port(sys.argv[2])
    marks = sys.argv[3:] or sorted(k for k in record if k.startswith("npc "))
    total = {f: 0 for f in FIELDS}
    total["count"] = 0
    for mark in marks:
        want = record.get(mark)
        got = port.get(mark)
        if want is None:
            print("%s: not in the record" % mark)
            continue
        if got is None:
            print("%s: not drawn by the port (%d record draws)" % (mark, len(want)))
            total["count"] += len(want)
            continue
        mism = {f: 0 for f in FIELDS}
        count_bad = 0
        if len(want) != len(got):
            count_bad = abs(len(want) - len(got))
        for w_row, g_row in zip(want, got):
            w = norm(w_row, "record")
            g = norm(g_row, "port")
            for f in FIELDS:
                if not same(f, w[f] if f != "tex" else w[f], g[f] if f != "tex" else g[f]):
                    mism[f] += 1
        total["count"] += count_bad
        for f in FIELDS:
            total[f] += mism[f]
        print("%s: record %d draws, port %d draws; mismatches %s; draw-count diff %d" % (
            mark, len(want), len(got), {k: v for k, v in mism.items() if v} or "none", count_bad))
    for m in sorted(skipped):
        print("skipped (not in the generic path): %s" % m)
    print("TOTAL draw-list mismatches: %s" % ({k: v for k, v in total.items() if v} or "none"))


if __name__ == "__main__":
    main()
