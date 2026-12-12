#!/usr/bin/env python3
"""Generate rust/crates/terraria_rs/src/content_sets.rs: the `*.Sets` tables of pristine ID classes as sparse sets
(platform step 0b, plans/62, PLATFORM_ARCHITECTURE §10 rule 1). `ItemID.Sets` stay in item/id_sets.rs
(tools/gen-item-defaults.py); this covers NPCID, ProjectileID, MountID, TileID (with its nested classes), BuffID and
ArmorIDs.Wing and AmmoID, plus the `Main.tile*` type tables native code reads that are plain `x[N] = true;` lines in Main.cs.

A set is `IdSet` (item/id_sets.rs): its default and the ids that differ, sorted, read by binary search, so nothing is
sized by a content count and a registry can add rows. Only `Factory.CreateBoolSet(...)` / `CreateIntSet(...)` with
literal or same-class constant arguments are read; other forms are listed with -v and left out.

    tools/gen-content-sets.py           write the file
    tools/gen-content-sets.py --check   exit 1 if the file on disk differs (fixed point)
"""
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PRISTINE = os.path.join(ROOT, "pristine", "Terraria")
OUT = os.path.join(ROOT, "rust", "crates", "terraria_rs", "src", "content_sets.rs")

# (rust module, file, the class path whose Sets are read, the id family for constants)
FAMILIES = [
    ("npc", "ID/NPCID.cs", ["NPCID", "Sets"], "NPCID"),
    ("projectile", "ID/ProjectileID.cs", ["ProjectileID", "Sets"], "ProjectileID"),
    ("mount", "ID/MountID.cs", ["MountID", "Sets"], "MountID"),
    ("tile", "ID/TileID.cs", ["TileID", "Sets"], "TileID"),
    ("buff", "ID/BuffID.cs", ["BuffID", "Sets"], "BuffID"),
    ("wing", "ID/ArmorIDs.cs", ["ArmorIDs", "Wing", "Sets"], None),
    ("ammo", "ID/AmmoID.cs", ["AmmoID", "Sets"], "AmmoID"),
]
# Main.cs type tables set by `name[N] = true;` lines (read in Main.Initialize).
MAIN_TABLES = ["tileRope", "tileBouncy", "tileCut", "tileTable", "tileFrameImportant", "tileAxe", "tileHammer", "tileSolid", "tileSolidTop", "tileNoAttach"]


def snake(name):
    # An acronym with a lowercase tail (NPCs, CCed) is one word: Npcs, Cced.
    name = re.sub(r"([A-Z]{2,})(s|ed)(?=[A-Z_]|$)", lambda m: m.group(1).capitalize() + m.group(2), name)
    s = re.sub(r"(?<=[a-z0-9])(?=[A-Z])", "_", name)
    s = re.sub(r"(?<=[A-Z])(?=[A-Z][a-z])", "_", s)
    return s.upper()


def split_top(text):
    out, depth, cur = [], 0, ""
    for ch in text:
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
        if ch == "," and depth == 0:
            out.append(cur)
            cur = ""
        else:
            cur += ch
    if cur.strip():
        out.append(cur)
    return [a.strip() for a in out]


def constants(lines, family):
    """`public const T Name = N;` (or AmmoID's `public static int`) of the family class (the id names `Family.Name` and bare `Name` resolve to)."""
    out = {}
    for l in lines:
        m = re.match(r"^\t+public (?:const|static) (?:short|int|ushort) (\w+) = (-?\d+);", l)
        if m:
            out[m.group(1)] = int(m.group(2))
            if family:
                out[family + "." + m.group(1)] = int(m.group(2))
    return out


def find_class(lines, path):
    """Line range (start, end) of the nested class `path` (by indentation)."""
    start, depth = 0, 0
    for name in path:
        pat = re.compile(r"^" + "\t" * depth + r"public (?:static )?(?:sealed )?class " + re.escape(name) + r"\b")
        start = next(i for i in range(start, len(lines)) if pat.match(lines[i]))
        depth += 1
    close = "\t" * (depth - 1) + "}"
    end = next(i for i in range(start + 1, len(lines)) if lines[i] == close)
    return start, end, depth


def read_sets(path, cls, family):
    lines = open(os.path.join(PRISTINE, path), encoding="utf-8").read().split("\n")
    consts = constants(lines, family)
    start, end, depth = find_class(lines, cls)
    out, skipped = {}, []
    prefix = []  # nested class names inside Sets
    i = start + 1
    while i < end:
        line = lines[i]
        m = re.match(r"^(\t+)public (?:static )?class (\w+)", line)
        if m:
            level = len(m.group(1)) - depth
            prefix = prefix[:level] + [m.group(2)]
            i += 1
            continue
        if re.match(r"^\t+}$", line):
            level = len(line) - 1 - depth
            prefix = prefix[:level]
            i += 1
            continue
        if "public static " not in line or "Factory.Create" not in line and not line.rstrip().endswith(("(", ",")):
            i += 1
            continue
        text = line.strip()
        j = i
        while not text.endswith(";"):
            j += 1
            text += " " + lines[j].strip()
        i = j + 1
        m = re.match(r"^public static (bool|int)\[\] (\w+) = Factory\.Create(Bool|Int)Set\((.*)\);$", text)
        name = "_".join(prefix + [text.split("=")[0].split()[-1]]) if "=" in text else text
        if not m:
            skipped.append(name)
            continue
        kind = m.group(1)
        args = split_top(m.group(4)) if m.group(4).strip() else []
        default = 0 if kind == "bool" else -1
        if args and args[0] in ("true", "false"):
            default = 1 if args[0] == "true" else 0
            args = args[1:]
        elif args and kind == "int" and re.match(r"^-?\d+$", args[0]):
            default = int(args[0])
            args = args[1:]
        vals, ok = [], True
        for a in args:
            a = re.sub(r"^\((?:short|int|ushort)\)", "", a)
            if re.match(r"^-?\d+$", a):
                vals.append(int(a))
            elif a in consts:
                vals.append(consts[a])
            else:
                ok = False
                break
        if not ok:
            skipped.append(name)
            continue
        if kind == "bool":
            pairs = [(v, 1 - default) for v in vals]
        else:
            if len(vals) % 2:
                skipped.append(name)
                continue
            pairs = [(vals[k], vals[k + 1]) for k in range(0, len(vals), 2)]
        last = {}
        for key, value in pairs:
            last[key] = value
        full = ".".join(cls + prefix + [m.group(2)])
        if written_after_init(m.group(2)):
            skipped.append(name + " (written at load)")
            continue
        out["_".join(prefix + [m.group(2)])] = (kind, default, sorted((k, v) for k, v in last.items() if v != default), full)
    return out, skipped


_WRITTEN = None


def written_after_init(name):
    """Whether pristine writes `Name[...] = ...` anywhere (the set is then computed at load, not by its initializer)."""
    global _WRITTEN
    if _WRITTEN is None:
        _WRITTEN = set()
        pat = re.compile(r"\b(\w+)\[[^\]\n]+\]\s*=[^=]")
        for root, _, files in os.walk(PRISTINE):
            for f in files:
                if f.endswith(".cs"):
                    text = open(os.path.join(root, f), encoding="utf-8", errors="replace").read()
                    _WRITTEN.update(pat.findall(text))
    return name in _WRITTEN


def read_launcher_matches():
    """`AmmoID.Sets.SpecificLauncherAmmoProjectileMatches`: launcher -> [(ammo, projectile)], in pristine order."""
    text = open(os.path.join(PRISTINE, "ID", "AmmoID.cs"), encoding="utf-8").read()
    start = text.index("SpecificLauncherAmmoProjectileMatches = new Dictionary<int, Dictionary<int, int>>")
    end = text.index("};", start)
    out = []
    for m in re.finditer(r"\{\s*(\d+),\s*new Dictionary<int, int>\s*\{(.*?)\}\s*\}", text[start:end], re.S):
        pairs = [(int(a), int(b)) for a, b in re.findall(r"\{\s*(\d+),\s*(\d+)\s*\}", m.group(2) + "}")]  # the lazy match stops before the last pair's brace
        out.append((int(m.group(1)), pairs))
    if not out:
        sys.exit("gen-content-sets: SpecificLauncherAmmoProjectileMatches not understood")
    return out


def read_main_tables():
    """The `Main.tile*` type tables, replayed in file order over Main.cs's initialisation (before line 11000): `name[N] = true|false;`,
    the same inside a `for (int v = A; v <= B; v++)` loop (direct body lines only) and `AddEchoFurnitureTile(N);` (tileFrameImportant).
    A form this does not read shows up in the start-up sweep (CONTENT_SETS_SWEEP=1: `Main.tileX[id] managed .. native ..`)."""
    lines = open(os.path.join(PRISTINE, "Main.cs"), encoding="utf-8").read().split("\n")[:11000]
    state = {name: {} for name in MAIN_TABLES}
    loop = None  # (indent, var, ids)
    assign = re.compile(r"^(\t+)(\w+)\[(\w+)\] = (true|false);$")
    for l in lines:
        if loop and l == "\t" * loop[0] + "}":
            loop = None
            continue
        m = re.match(r"^(\t+)for \((?:ushort|int) (\w+) = (\d+); \2 (<|<=) (\d+); \2\+\+\)$", l)
        if m:
            hi = int(m.group(5)) + (1 if m.group(4) == "<=" else 0)
            loop = (len(m.group(1)), m.group(2), range(int(m.group(3)), hi))
            continue
        m = re.match(r"^\t+AddEchoFurnitureTile\((\d+)\);$", l)
        if m:
            state["tileFrameImportant"][int(m.group(1))] = 1
            continue
        m = assign.match(l)
        if not m or m.group(2) not in state:
            continue
        indent, name, idx, val = len(m.group(1)), m.group(2), m.group(3), 1 if m.group(4) == "true" else 0
        if loop and indent == loop[0] + 1 and idx == loop[1]:
            for k in loop[2]:
                state[name][k] = val
        elif idx.isdigit() and indent == 2:
            state[name][int(idx)] = val
    out = {}
    for name in MAIN_TABLES:
        ids = sorted(k for k, v in state[name].items() if v)
        if not ids:
            sys.exit("gen-content-sets: no " + name + " lines in Main.cs")
        out[name] = ("bool", 0, [(k, 1) for k in ids], "Main." + name)
    return out


def render(groups):
    o = ["//! GENERATED by tools/gen-content-sets.py from pristine ID/*.cs (`*.Sets`) and Main.cs. Do not edit by hand.",
         "//!",
         "//! Platform step 0b (plans/62, PLATFORM_ARCHITECTURE §10 rule 1): the vanilla content sets native code reads, as",
         "//! sparse sets (a default and the ids that differ, binary-searched): nothing here is sized by a content count. The",
         "//! mod registry adds rows to these (vanilla's first). `ItemID.Sets` are in item/id_sets.rs.",
         "",
         "#![allow(clippy::all)]",
         "",
         "pub use crate::item::id_sets::IdSet;",
         ""]
    for module, sets in groups:
        o.append("pub mod " + module + " {")
        o.append("    use super::IdSet;")
        if module == "ammo":
            o.append("    /// `AmmoID.Sets.SpecificLauncherAmmoProjectileMatches`: launcher -> (ammo, projectile), pristine order.")
            o.append("    pub static SPECIFIC_LAUNCHER_AMMO_PROJECTILE_MATCHES: &[(i32, &[(i32, i32)])] = &[")
            for launcher, pairs in LAUNCHERS:
                o.append("        (%d, &[%s])," % (launcher, ", ".join("(%d, %d)" % p for p in pairs)))
            o.append("    ];")
            o.append("    /// The projectile `ammo` fires from `launcher`, when the dictionary has both.")
            o.append("    pub fn specific_launcher_projectile(launcher: i32, ammo: i32) -> Option<i32> {")
            o.append("        let (_, pairs) = SPECIFIC_LAUNCHER_AMMO_PROJECTILE_MATCHES.iter().find(|(l, _)| *l == launcher)?;")
            o.append("        pairs.iter().find(|(a, _)| *a == ammo).map(|(_, p)| *p)")
            o.append("    }")
        for name in sorted(sets):
            kind, default, entries, full = sets[name]
            o.append("    /// `" + full + "` (" + kind + " set).")
            body = ", ".join("(%d, %d)" % e for e in entries)
            o.append("    pub static " + snake(name) + ": IdSet = IdSet { default: %d, entries: &[%s] };" % (default, body))
        o.append("}")
        o.append("")
    o.append("/// A set by its pristine name (`NPCID.Sets.CountsAsCritter`, `Main.tileRope`, ...): the start-up sweep compares")
    o.append("/// every set with the managed array through `trs_content_set_value`.")
    o.append("pub fn by_name(name: &str) -> Option<&'static IdSet> {")
    o.append("    Some(match name {")
    for module, sets in groups:
        for n in sorted(sets):
            o.append('        "%s" => &%s::%s,' % (sets[n][3], module, snake(n)))
    o.append("        _ => return None,")
    o.append("    })")
    o.append("}")
    o.append("")
    o.append("/// Every set name, in file order (`trs_content_set_name`).")
    o.append("pub static NAMES: &[&str] = &[")
    for module, sets in groups:
        for n in sorted(sets):
            o.append('    "%s",' % sets[n][3])
    o.append("];")
    o.append("")
    return "\n".join(o)


LAUNCHERS = []


def main():
    LAUNCHERS.extend(read_launcher_matches())
    groups, skipped = [], []
    for module, path, cls, family in FAMILIES:
        sets, skip = read_sets(path, cls, family)
        groups.append((module, sets))
        skipped += [module + "." + s for s in skip]
    groups.append(("main", read_main_tables()))
    text = render(groups)
    count = sum(len(s) for _, s in groups)
    if "--check" in sys.argv:
        same = os.path.exists(OUT) and open(OUT, encoding="utf-8").read() == text
        print("gen-content-sets: %d sets, %d left out; %s" % (count, len(skipped), "same" if same else "differs"))
        return 0 if same else 1
    open(OUT, "w", encoding="utf-8").write(text)
    print("gen-content-sets: %d sets, %d left out; wrote %s" % (count, len(skipped), os.path.relpath(OUT, ROOT)))
    if "-v" in sys.argv:
        for s in skipped:
            print("  left out " + s)
    return 0


if __name__ == "__main__":
    sys.exit(main())
