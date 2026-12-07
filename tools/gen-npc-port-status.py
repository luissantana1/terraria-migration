#!/usr/bin/env python3
"""NPC port census (plan 69, 7c part 5): which NPC types have a ported frame path, a ported draw path, and a
PORTED_DRAW entry, against vanilla's FindFrame and DrawNPCDirect branches.

    tools/gen-npc-port-status.py            print the counts
    tools/gen-npc-port-status.py --groups   print the remaining groups (type ids)
    tools/gen-npc-port-status.py --list     print one row per type that is not drawn yet

Vanilla side (read only, `terraria-reference/decompiled-pristine`): the type ids named in a type condition
(`type == N`, `typeCache == N`, `case N:`) inside `FindFrame` (NPC.cs) and `DrawNPCDirect` (Main.cs), each with the
method that holds it. A type with no FindFrame condition has the generic frame (the sim's / snapshot's `frame`).
Port side: the frame groups in `npc_frame.rs`, plus 668 (the snapshot's frame), and `PORTED_DRAW` in `npcs.rs`.
Approximate: a type named only through a set (`NPCID.Sets`) is not seen; the census says so.
"""
import os
import re
import sys
from collections import defaultdict  # noqa: F401

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REF = os.path.join(ROOT, "..", "terraria-reference", "decompiled-pristine", "Terraria")
PRESENT = os.path.join(ROOT, "rust", "crates", "trs_present", "src")
CLIENT = os.path.join(ROOT, "rust", "crates", "trs_client", "src", "npcs.rs")
METHOD = re.compile(r"^\t(?:public|private|internal|protected|static)[^=;]*\(")
TYPE_COND = re.compile(r"\b(?:typeCache|type|npc\.type|rCurrentNPC\.type|n\.type)\s*(?:==|!=)\s*(\d+)\b|\bcase\s+(\d+)\s*:")


def scan(lines, lo, hi):
    """(type -> set of enclosing method names) for the type conditions in lines[lo:hi]."""
    found = defaultdict(set)
    method = "?"
    for i in range(lo, hi):
        line = lines[i]
        if METHOD.match(line):
            m = re.search(r"(\w+)\s*\(", line)
            method = m.group(1) if m else "?"
        for m in TYPE_COND.finditer(line):
            found[int(m.group(1) or m.group(2))].add(method)
    return found


def read_lines(path):
    with open(path, encoding="utf-8") as f:
        return f.read().split("\n")


def line_of(lines, needle, start=0):
    for i in range(start, len(lines)):
        if needle in lines[i]:
            return i
    sys.exit("not found: " + needle)


def port_sets():
    text = open(os.path.join(PRESENT, "npc_frame.rs"), encoding="utf-8").read()
    frame = set()
    for name in ["WALK_GROUP", "FLYER_GROUP", "FIGHTER_GROUP", "ZOMBIE_GROUP", "FAELING_GROUP", "SKELETON_GROUP",
                 "TOWN_PLAIN_GROUP", "TOWN_PET_SLIME_GROUP", "TOWN_EXTRA_GROUP"]:
        m = re.search(r"const " + name + r": \[i32; \d+\] = \[(.*?)\];", text, re.S)
        if not m:
            sys.exit("group not found: " + name)
        frame.update(int(v) for v in re.findall(r"\d+", m.group(1)))
    frame.add(668)  # the Deerclops: its frame is the snapshot's
    text = open(CLIENT, encoding="utf-8").read()
    m = re.search(r"pub const PORTED_DRAW: \[i32; \d+\] = \[(.*?)\];", text, re.S)
    if not m:
        sys.exit("PORTED_DRAW not found")
    draw = set(int(v) for v in re.findall(r"\d+", m.group(1)))
    return frame, draw


def main():
    npc = read_lines(os.path.join(REF, "NPC.cs"))
    main_cs = read_lines(os.path.join(REF, "Main.cs"))
    total = int(re.search(r"npcFrameCount = new int\[(\d+)\]", "\n".join(main_cs)).group(1))
    ff_lo = line_of(npc, "public void FindFrame()")
    ff_hi = line_of(npc, "private static int FindFrame_FromSequence")
    dr_lo = line_of(main_cs, "public void DrawNPCDirect(SpriteBatch")
    dr_hi = line_of(main_cs, "private static void GetMoonlordSmolBulletWarningTimes")
    ff = scan(npc, ff_lo, ff_hi)
    dr = scan(main_cs, dr_lo, dr_hi)
    frame, draw = port_sets()
    # Candidates: a type condition in FindFrame or DrawNPCDirect. Generic branches also match (`type == 1`
    # in shared code), so these are upper bounds for "has a special branch".
    ff_c = {t for t in ff}
    dr_c = {t for t in dr}
    not_drawn = [t for t in range(total) if t not in draw]
    frame_no_draw = sorted(frame - draw)
    no_frame = [t for t in not_drawn if t not in frame]
    print(f"types {total} (npcFrameCount)")
    print(f"drawn by the client (PORTED_DRAW) {len(draw)}; not drawn {len(not_drawn)}")
    print(f"frame path ported (groups + 668) {len(frame)}; of them drawn {len(frame & draw)}; "
          f"frame ported, not drawn {len(frame_no_draw)} (quick wins: a draw check each)")
    print(f"not drawn and no frame path: {len(no_frame)}; with a FindFrame condition (candidate) "
          f"{len([t for t in no_frame if t in ff_c])}; with a DrawNPCDirect condition (candidate) "
          f"{len([t for t in no_frame if t in dr_c])}")
    if "--list" in sys.argv:
        for t in not_drawn:
            print(f"{t} frame={'Y' if t in frame else 'n'} ff={'Y' if t in ff_c else 'n'} dr={'Y' if t in dr_c else 'n'}")
        return
    if "--groups" in sys.argv:
        print("frame ported, not drawn:", " ".join(str(t) for t in frame_no_draw))
        print("not drawn, no frame path, FindFrame candidate:", " ".join(str(t) for t in no_frame if t in ff_c))
        print("not drawn, DrawNPCDirect candidate:", " ".join(str(t) for t in not_drawn if t in dr_c))
        return


if __name__ == "__main__":
    main()
