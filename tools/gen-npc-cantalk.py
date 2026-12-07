#!/usr/bin/env python3
"""Generate the per-type constants of NPC.CanTalk (plan 69, 7c part 3, step 2) from pristine source.

NPC.CanTalk (pristine NPC.cs 6664-6673):

    isLikeATownNPC && aiStyle == 7 && velocity.Y == 0f  ->  !NPCID.Sets.IsTownPet[type]

and isLikeATownNPC (NPC.cs 6887) is `type == 453 || townNPC`. Of these, `townNPC` and `aiStyle` are set in
`NPC.SetDefaults` (pristine NPC.cs 8461-17897) and are not in the snapshot; `velocity.Y` is per instance and the caller
passes it. `IsTownPet` is a `NPCID.Sets` bool set (ID/NPCID.cs), read the same way as the town block's sets.

For each type, the last applicable assignment of `townNPC` and of `aiStyle` in SetDefaults is taken (the assignments
are sequential under if/else chains; the chains' conditions are evaluated per type by tools/gen-npc-trail-readers.py's
three-valued evaluator). A type whose assignment depends on a condition that is not a type test is an error, so the
table is exact or the script stops.

Output: rust/crates/trs_present/src/npc_cantalk.rs, one row per type that isLikeATownNPC at SetDefaults (`type == 453`
included). Types not in the table are not town-like, so CanTalk is false for them.

Per-instance caveat (reported, not hidden): `aiStyle` is written outside SetDefaults at NPC.cs 54024 (`aiStyle = 3`,
type 369 with `ai[3] != 0` and `homeless && wet`). The table gives the SetDefaults value; a caller that needs the live
value must pass the instance's `aiStyle` to `can_talk`.

    tools/gen-npc-cantalk.py           write the file
    tools/gen-npc-cantalk.py --check   exit 1 if the file on disk differs
"""
import importlib.util
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PRISTINE = os.path.join(ROOT, "..", "terraria-reference", "decompiled-pristine", "Terraria")
NPC_SRC = os.path.join(PRISTINE, "NPC.cs")
ID_SRC = os.path.join(PRISTINE, "ID", "NPCID.cs")
OUT = os.path.join(ROOT, "rust", "crates", "trs_present", "src", "npc_cantalk.rs")
TOWN_LIKE_EXTRA = 453  # NPC.cs isLikeATownNPC: `if (type == 453) return true;`


def load_trail():
    spec = importlib.util.spec_from_file_location("gen_npc_trail_readers", os.path.join(ROOT, "tools", "gen-npc-trail-readers.py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def setdefaults_range(lines, clean):
    start = next(i for i, l in enumerate(lines) if "public void SetDefaults(int Type" in l)
    depth = 0
    for i in range(start, len(lines)):
        s = clean(lines[i])
        depth += s.count("{") - s.count("}")
        if depth == 0 and i > start:
            return start + 1, i + 1
    sys.exit("SetDefaults: no closing brace")


def assignments(trail, lines, first, last):
    """(line, name, value, guard) for each `townNPC = ...;` and `aiStyle = ...;` statement in SetDefaults."""
    found = []

    def collect(no, s, stack):
        m = re.match(r"(townNPC|aiStyle)\s*=\s*(true|false|-?\d+)\s*;", s)
        if not m:
            sys.exit(f"NPC.cs line {no}: unexpected write {s!r}")
        value = {"true": 1, "false": 0}.get(m.group(2), None)
        value = int(m.group(2)) if value is None else value
        found.append((no, m.group(1), value, trail.guard_of(stack)))

    trail.scan_region(lines, first, last, {}, collect, pattern=r"^(townNPC|aiStyle)\s*=[^=]")
    return found


def per_type(trail, found, count):
    """type -> {'townNPC': bool, 'aiStyle': int}, from the last applicable assignment of each name."""
    out = {}
    for t in range(count):
        row = {"townNPC": False, "aiStyle": 0}
        for name in ("townNPC", "aiStyle"):
            applicable = []
            for no, n, value, guard in found:
                if n != name:
                    continue
                r = trail.evaluate(guard, t, None)
                if r is trail.U:
                    sys.exit(f"NPC.cs line {no}: {name} assignment under a condition that is not a type test (type {t})")
                if r is trail.T:
                    applicable.append((no, value))
            if applicable:
                row[name] = applicable[-1][1]
        out[t] = row
    return out


def set_values(lines, name):
    """{id: value} of `public static bool[] name = Factory.CreateBoolSet(...)` in NPCID.Sets."""
    hits = [l for l in lines if re.search(r"\bstatic\s+bool\[\]\s+" + name + r"\s*=", l)]
    if len(hits) != 1:
        sys.exit(f"{name}: expected one definition, found {len(hits)}")
    m = re.search(r"Factory\.CreateBoolSet\((.*)\);", hits[0])
    if not m:
        sys.exit(f"{name}: not a bool set")
    return {int(v) for v in re.findall(r"-?\d+", m.group(1))}


def npc_count(id_lines):
    hit = [l for l in id_lines if re.search(r"public\s+(static\s+)?(readonly\s+)?(int|short)\s+Count\s*=", l)]
    if not hit:
        sys.exit("NPCID.Count not found")
    return int(re.search(r"=\s*(\d+)", hit[0]).group(1))


def build():
    trail = load_trail()
    npc_lines = open(NPC_SRC, encoding="utf-8").read().split("\n")
    id_lines = open(ID_SRC, encoding="utf-8").read().split("\n")
    count = npc_count(id_lines)
    first, last = setdefaults_range(npc_lines, trail.clean)
    found = assignments(trail, npc_lines, first, last)
    table = per_type(trail, found, count)
    pets = set_values(id_lines, "IsTownPet")
    rows = []
    for t in range(count):
        town = table[t]["townNPC"] or t == TOWN_LIKE_EXTRA
        if town:
            rows.append((t, table[t]["aiStyle"], t in pets))
    return count, rows


def render(count, rows):
    body = [
        f"\t\tTalkRow {{ npc_type: {t}, ai_style: {a}, is_town_pet: {'true' if p else 'false'} }},"
        for t, a, p in rows
    ]
    return "\n".join([
        "//! Generated by tools/gen-npc-cantalk.py from pristine NPC.cs (`SetDefaults`: `townNPC` and `aiStyle`; `isLikeATownNPC`;",
        "//! `CanTalk`) and ID/NPCID.cs (`Sets.IsTownPet`). Do not edit. Plan 69, 7c part 3 (step 2).",
        "",
        "/// One type that is `isLikeATownNPC` (`townNPC`, or type 453), with the constants `CanTalk` reads.",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
        "pub struct TalkRow {",
        "    pub npc_type: i32,",
        "    /// `aiStyle` after `SetDefaults` (the spawn value; see the module note on the runtime write).",
        "    pub ai_style: i32,",
        "    /// `NPCID.Sets.IsTownPet[type]`.",
        "    pub is_town_pet: bool,",
        "}",
        "",
        f"/// `NPCID.Count` (the registry size the rows are drawn from).",
        f"pub const NPC_TYPE_COUNT: usize = {count};",
        "",
        f"/// The town-like types, sorted by type ({len(rows)} rows).",
        f"pub const NPC_TOWN_LIKE: [TalkRow; {len(rows)}] = [",
        *body,
        "];",
        "",
    ])


def main():
    count, rows = build()
    out = render(count, rows)
    if "--check" in sys.argv:
        on_disk = open(OUT, encoding="utf-8").read() if os.path.exists(OUT) else ""
        if on_disk != out:
            print(f"differs: {OUT}")
            sys.exit(1)
        print(f"up to date: {len(rows)} town-like types of {count}")
        return
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(out)
    print(f"wrote {len(rows)} town-like types of {count}: {OUT}")


if __name__ == "__main__":
    main()
