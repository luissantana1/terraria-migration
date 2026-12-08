#!/usr/bin/env python3
"""Plan 69 (7c part 5 step 2): the port against vanilla for every NPC type the all-types sweep dumped.

usage: npc-sweep-compare.py <sweep log> <DRAW_RECORD jsonl> <port output> [--json OUT] [--ported-draw RS]

<sweep log>: the probe's stdout with NPC_SWEEP_ALL=1 (`[draw-state]`, `[frame-seq]`, `[sweep-throw]` lines).
<DRAW_RECORD jsonl>: vanilla's draws of the same run (marks `npc <type>f0|fm|fl|fw|fa|fb`; fw is frame 0 while wet; fa and fb
  are the AI draw states, whose mismatches are noted ("AI-state draw mismatches") without changing the status).
<port output>: `examples/npc_sweep_check` on the sweep log (draw JSON lines under `npc` marks, frame JSON lines).

Per type (every type in the sweep), the statuses it can take:
- THROWS: vanilla threw in the setup, a draw or a FindFrame (`[sweep-throw]`); not compared, listed with the exception.
- DRAW: a draw of one of the four states differs from vanilla (fields as tools/npc-draw-compare.py; the draw count too),
  and the type is in the port's draw tables (PORTED_DRAW, or 668 and 677 with their own draws).
- NO_PORT_PATH: a draw differs for a type outside the port's draw tables (the generic draw is not vanilla's for it), or a
  tick's frame differs while the port's `advance_fx` did not handle that tick (no frame path for that state).
- The frame rows carry two phases: ticks 0-119 at ai[] 0 and the AI-state phase (`ph=ai`, ticks 120-389, the last 30 `wet`). In the AI-state
  phase a tick the port does not handle is noted ("AI-state ticks without a port path") and does not change the status; a
  handled tick that differs is FRAME, as in the first phase.
- FRAME: a tick's frame index, spriteDirection, frameCounter or spawned effects (dust, gore, bubbles) differ while the port
  handled the tick.
- UNSTABLE: vanilla's own draw or frame of the type differs between two runs of the sweep (`--second-log`,
  `--second-record`): the type is not compared as a pass. (Type 696 draws from a source the probe does not seed.)
- PASS: none of the above. Only PASS types may be enabled in PORTED_DRAW (tools/gen-npc-ported-draw.py).

The frame index is compared as `frame.Y / frame.Height` for every type but RAW_FRAME (677 the Faeling's raw `frame.Y` row,
564/565's, 594's and 696's raw cell index). SIM_FRAME types (668, 576, 577) take their frame from the simulation (`frame_sim`): not swept.
Exit status 0; the report is printed, `--json` writes the machine-readable list of PASS types.
"""
import importlib.util
import json
import math
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
_spec = importlib.util.spec_from_file_location("ndc", os.path.join(HERE, "npc-draw-compare.py"))
ndc = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ndc)

SPECIAL_DRAW = {668, 677}
# The Deerclops' frame is the simulation's (the snapshot's `frame`, from `frame_sim`, plan 69 7c part 2): the frame layer
# has no frame for it, so the sweep (draw-time frames only) does not compare its frames. Its draws are compared.
SIM_FRAME = {668, 576, 577}
# The types whose `frame.Y` is a raw cell index (the draw cuts its sheet from it): compared as `fy`, not `frame.Y / frame.Height`.
RAW_FRAME = {677, 564, 565, 594, 696}


def parse_kv(tokens):
    out = {}
    for t in tokens:
        if "=" in t:
            k, v = t.split("=", 1)
            out[k] = v
    return out


def read_sweep(path):
    types = set()
    frames = {}
    throws = {}
    throw_labels = set()
    frame_throw = set()
    for line in open(path, encoding="utf-8"):
        line = line.rstrip("\n")
        if line.startswith("[frame-seq] npc "):
            parts = line[len("[frame-seq] npc "):].split()
            t = int(parts[0])
            kv = parse_kv(parts[1:])
            frames.setdefault(t, []).append(kv)
            types.add(t)
        elif line.startswith("[sweep-throw] type "):
            m = re.match(r"\[sweep-throw\] type (\d+) (.*)", line)
            throws.setdefault(int(m.group(1)), []).append(m.group(2))
            types.add(int(m.group(1)))
            d = re.match(r"draw (\S+) ", m.group(2))
            if d:
                throw_labels.add("npc " + d.group(1))
            if m.group(2).startswith("frame "):
                frame_throw.add(int(m.group(1)))
        elif line.startswith("[sweep-throw-ai] type "):
            # Vanilla threw in the AI-state phase: the phase ends there for the type (its rows so far are compared).
            m = re.match(r"\[sweep-throw-ai\] type (\d+) ", line)
            frame_throw.add(int(m.group(1)))
    return types, frames, throws, throw_labels, frame_throw


def read_port_split(path):
    """The port's draw lists (by mark, as tools/npc-draw-compare.py reads them) and its frame rows (by type)."""
    draws, frames, cur = {}, {}, None
    for line in open(path, encoding="utf-8"):
        line = line.strip()
        if not line:
            continue
        row = json.loads(line)
        if "frame" in row:
            frames.setdefault(row["frame"], []).append(row)
        elif "mark" in row:
            cur = row["mark"]
            draws.setdefault(cur, [])
        elif "skip" not in row and cur is not None:
            draws[cur].append(row)
    return draws, frames


def ported_draw(rs_path):
    text = open(rs_path, encoding="utf-8").read()
    m = re.search(r"pub const PORTED_DRAW: \[i32; \d+\] = \[(.*?)\];", text, re.S)
    return {int(x) for x in re.findall(r"-?\d+", m.group(1))}


def same_float(a, b):
    return abs(a - b) <= ndc.CLOSE


def main(argv):
    args = list(argv)
    json_out = None
    rs = os.path.join(HERE, "..", "rust", "crates", "trs_client", "src", "npc_ported_draw.rs")
    if "--json" in args:
        i = args.index("--json"); json_out = args[i + 1]; del args[i:i + 2]
    if "--ported-draw" in args:
        i = args.index("--ported-draw"); rs = args[i + 1]; del args[i:i + 2]
    second_log = second_record = None
    if "--second-log" in args:
        i = args.index("--second-log"); second_log = args[i + 1]; del args[i:i + 2]
    if "--second-record" in args:
        i = args.index("--second-record"); second_record = args[i + 1]; del args[i:i + 2]
    sweep_log, record_path, port_path = args
    types, frames, throws, throw_labels, frame_throw = read_sweep(sweep_log)
    record = ndc.read_record(record_path)
    port_draws, port_frames = read_port_split(port_path)
    enabled = ported_draw(rs)
    unstable = set()
    if second_log and second_record:
        # Vanilla repeatability: the same labels and frames from a second run of the sweep.
        _t2, frames2, _th2, _tl2, _ft2 = read_sweep(second_log)
        record2 = ndc.read_record(second_record)
        for t in types:
            if frames.get(t) != frames2.get(t):
                unstable.add(t)
            for suffix in ("f0", "fm", "fl", "fw"):
                mark = "npc %df%s" % (t, suffix[1])
                a, b = record.get(mark), record2.get(mark)
                if a is None or b is None:
                    continue
                if len(a) != len(b) or any(ndc.norm(x, "record") != ndc.norm(y, "record") for x, y in zip(a, b)):
                    unstable.add(t)

    rows = []
    counts = {"PASS": 0, "DRAW": 0, "NO_PORT_PATH": 0, "FRAME": 0, "THROWS": 0, "UNSTABLE": 0}
    passing = []
    for t in sorted(types):
        notes = []
        status = set()
        if t in unstable:
            status.add("UNSTABLE")
            notes.append("vanilla differs between two runs")
        if t in throws:
            status.add("THROWS")
            notes.append("; ".join(sorted(set(re.sub(r" at .*", "", x) for x in throws[t]))))
        draw_bad = 0
        ai_draw_bad = 0
        for suffix in ("f0", "fm", "fl", "fw", "fa", "fb"):
            mark = "npc %df%s" % (t, suffix[1])
            if mark in throw_labels:
                continue  # vanilla threw in this draw (listed under THROWS)
            want = record.get(mark)
            got = port_draws.get(mark)
            if want is None:
                continue
            if got is None:
                if suffix in ("fa", "fb"):
                    ai_draw_bad += len(want) or 1
                else:
                    draw_bad += len(want) or 1
                continue
            bad = abs(len(want) - len(got))
            for w_row, g_row in zip(want, got):
                w = ndc.norm(w_row, "record")
                g = ndc.norm(g_row, "port")
                for f in ndc.FIELDS:
                    if not ndc.same(f, w[f], g[f]):
                        bad += 1
            if suffix in ("fa", "fb"):
                ai_draw_bad += bad  # an AI draw state: noted only, as the AI-state frame ticks
            else:
                draw_bad += bad
        if ai_draw_bad:
            notes.append("AI-state draw mismatches %d" % ai_draw_bad)
        if draw_bad:
            if t in enabled or t in SPECIAL_DRAW:
                status.add("DRAW")
            else:
                status.add("NO_PORT_PATH")
            notes.append("draw mismatches %d" % draw_bad)
        frame_bad = 0
        nopath = 0
        ai_nopath = 0
        vrows = frames.get(t, []) if t not in SIM_FRAME else []
        prows = port_frames.get(t, []) if t not in SIM_FRAME else []
        if t in SIM_FRAME:
            notes.append("frame from the simulation (frame_sim): not swept")
        if t in frame_throw:
            prows = prows[:len(vrows)]  # vanilla stopped at its throw: the port's rows after it are not compared
        if vrows and len(prows) != len(vrows):
            frame_bad += abs(len(prows) - len(vrows))
        for v, p in zip(vrows, prows):
            idx_key = "fy" if t in RAW_FRAME else "index"
            v_index = int(v[idx_key])
            bad = []
            if v_index != p["index"]:
                bad.append("index")
            if int(v["dir"]) != p["dir"]:
                bad.append("dir")
            if not same_float(float(v["counter"]), float(p["counter"])):
                bad.append("counter")
            if int(v["fxdust"]) != p["dust"]:
                bad.append("dust")
            if int(v["fxgore"]) != p["gore"]:
                bad.append("gore")
            if int(v["fxemote"]) != p["emote"]:
                bad.append("emote")
            if bad:
                if not p["handled"]:
                    if v.get("ph") == "ai":
                        ai_nopath += 1  # an AI state the port does not handle (the client keeps its fallback): noted only
                    else:
                        nopath += 1
                else:
                    frame_bad += 1
        if nopath:
            status.add("NO_PORT_PATH")
            notes.append("frame ticks without a port path %d" % nopath)
        if ai_nopath:
            notes.append("AI-state ticks without a port path %d" % ai_nopath)
        if frame_bad:
            status.add("FRAME")
            notes.append("frame mismatches %d" % frame_bad)
        if not status:
            status.add("PASS")
            passing.append(t)
        for s in status:
            counts[s] += 1
        rows.append((t, sorted(status), "; ".join(notes)))

    print("%-5s %-22s %s" % ("type", "status", "notes"))
    ai_gaps = 0
    ai_draw_gaps = 0
    for t, status, note in rows:
        if status != ["PASS"] or note:
            print("%-5d %-22s %s" % (t, ",".join(status), note))
        if status == ["PASS"] and "AI-state ticks" in note:
            ai_gaps += 1
        if status == ["PASS"] and "AI-state draw" in note:
            ai_draw_gaps += 1
    print("PASS types with AI-state ticks the port does not handle: %d" % ai_gaps)
    print("PASS types with AI-state draw mismatches: %d" % ai_draw_gaps)
    print("types %d; PASS %d; counts %s" % (len(rows), len(passing), counts))
    if json_out:
        with open(json_out, "w", encoding="utf-8") as f:
            json.dump({"types": len(rows), "passing": passing,
                       "status": {str(t): s for t, s, _ in rows}}, f, indent=1)
            f.write("\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
