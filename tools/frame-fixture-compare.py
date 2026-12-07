#!/usr/bin/env python3
"""Compare two NPC frame fixture runs (plan 69, 7c part 2, step 4): NPC_FRAME_SIM off against on.

  tools/frame-fixture-compare.py <dump-off.jsonl> <dump-on.jsonl> <fx-off.jsonl> <fx-on.jsonl> [--tol-px 2] [--tol-vel 0.5]

Frame side (NPC_FRAME_DUMP lines, phase "after", keyed by tick, who and type):
  direction, spriteDirection, rotation for every covered type except 576/577/668;
  frame.Y, frameCounter and frame.Width for 576, 577 and 668 (the DD2 ogres and Deerclops, whose hit box and hover box
  read them). Each mismatch is one (tick, who, type, field) with both values.

Gameplay side (NPC_FRAME_FIXTURE logs, one line per tick): the player's position, velocity and life, and each active
NPC's (slot, type, position, velocity, life, direction). Compared per tick: player path within --tol-px / --tol-vel,
player life (hits taken and damage follow from it), and the NPC set and each NPC's state. The first differing tick is
named.

Exit status 0 when the mismatch counts are zero (rotation of 620/461 out of water excluded), 1 otherwise.
"""
import argparse
import json
import sys

SIM_TYPES_FULL = {576, 577, 668}


def load(path):
    with open(path) as f:
        return [json.loads(line) for line in f if line.strip()]


def after_index(rows):
    out = {}
    for r in rows:
        if r.get("phase") != "after":
            continue
        out[(r["tick"], r["who"], r["type"])] = r
    return out


def frame_compare(off_rows, on_rows):
    off, on = after_index(off_rows), after_index(on_rows)
    keys = sorted(set(off) | set(on))
    mismatches, compared = [], 0
    only_off = [k for k in keys if k in off and k not in on]
    only_on = [k for k in keys if k in on and k not in off]
    for k in keys:
        if k not in off or k not in on:
            continue
        a, b = off[k], on[k]
        t = k[2]
        if t in SIM_TYPES_FULL:
            fields = ["fy", "fc", "fw"]
        else:
            fields = ["dir", "sdir", "rot"]
        for f in fields:
            compared += 1
            va, vb = a[f], b[f]
            same = abs(va - vb) < 1e-6 if isinstance(va, float) or isinstance(vb, float) else va == vb
            if same:
                continue
            mismatches.append((k, f, va, vb))
    return {"compared": compared, "mismatches": mismatches,
            "only_off": only_off, "only_on": only_on,
            "covered_keys": len(keys)}


def gameplay_compare(off_rows, on_rows, tol_px, tol_vel):
    off = {r["tick"]: r for r in off_rows}
    on = {r["tick"]: r for r in on_rows}
    ticks = sorted(set(off) & set(on))
    player_bad, life_bad, npc_bad, npc_set_bad = [], [], [], []
    first = {}
    for t in ticks:
        a, b = off[t], on[t]
        if "px" in a and "px" in b:
            d = max(abs(a["px"] - b["px"]), abs(a["py"] - b["py"]))
            dv = max(abs(a["vx"] - b["vx"]), abs(a["vy"] - b["vy"]))
            if d > tol_px or dv > tol_vel:
                player_bad.append(t)
            if a["life"] != b["life"]:
                life_bad.append(t)
        na = {n[0]: n for n in a.get("npc", [])}
        nb = {n[0]: n for n in b.get("npc", [])}
        if set(na) != set(nb):
            npc_set_bad.append(t)
        for slot in set(na) & set(nb):
            x, y = na[slot], nb[slot]
            # slot, type, px, py, vx, vy, life, direction
            if x[1] != y[1] or abs(x[2] - y[2]) > tol_px or abs(x[3] - y[3]) > tol_px \
                    or abs(x[4] - y[4]) > tol_vel or abs(x[5] - y[5]) > tol_vel or x[6] != y[6] or x[7] != y[7]:
                npc_bad.append((t, slot, x[1]))
    res = {
        "ticks_compared": len(ticks),
        "player_path_bad": len(player_bad), "player_life_bad": len(life_bad),
        "npc_set_bad_ticks": len(npc_set_bad), "npc_state_bad": len(npc_bad),
        "first": {"player_path": player_bad[:1], "player_life": life_bad[:1],
                  "npc_set": npc_set_bad[:1], "npc_state": npc_bad[:1]},
    }
    total_life_off = lost(off_rows)
    total_life_on = lost(on_rows)
    res["life_lost_off"], res["life_lost_on"] = total_life_off, total_life_on
    return res


def lost(rows):
    total, prev = 0, None
    for r in rows:
        if "life" not in r:
            continue
        if prev is not None and r["life"] < prev:
            total += prev - r["life"]
        prev = r["life"]
    return total


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("dump_off")
    ap.add_argument("dump_on")
    ap.add_argument("fx_off")
    ap.add_argument("fx_on")
    ap.add_argument("--tol-px", type=float, default=2.0)
    ap.add_argument("--tol-vel", type=float, default=0.5)
    a = ap.parse_args()

    fr = frame_compare(load(a.dump_off), load(a.dump_on))
    print(f"frame: compared {fr['compared']} field values over {fr['covered_keys']} (tick, who, type) keys")
    print(f"frame: mismatches {len(fr['mismatches'])}")
    print(f"frame: keys only in off {len(fr['only_off'])}, only in on {len(fr['only_on'])}")
    for k, f, va, vb in fr["mismatches"][:10]:
        print(f"  MISMATCH tick={k[0]} who={k[1]} type={k[2]} {f}: off={va} on={vb}")

    gp = gameplay_compare(load(a.fx_off), load(a.fx_on), a.tol_px, a.tol_vel)
    print(f"gameplay: ticks compared {gp['ticks_compared']}")
    print(f"gameplay: player path bad {gp['player_path_bad']}, player life bad {gp['player_life_bad']} "
          f"(life lost off {gp['life_lost_off']}, on {gp['life_lost_on']})")
    print(f"gameplay: NPC set bad ticks {gp['npc_set_bad_ticks']}, NPC state bad {gp['npc_state_bad']}")
    print(f"gameplay: first differing ticks {gp['first']}")

    ok = (not fr["mismatches"] and not fr["only_off"] and not fr["only_on"]
          and gp["player_path_bad"] == 0 and gp["player_life_bad"] == 0
          and gp["npc_set_bad_ticks"] == 0 and gp["npc_state_bad"] == 0)
    print("RESULT: " + ("PASS" if ok else "FAIL"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
