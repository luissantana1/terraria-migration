#!/usr/bin/env python3
"""Generate the item lookup tables (plans/59-item-module-roadmap.md, ABI 38 step 2b).

Reads the pristine source with plain file reads (no game run) and writes the sparse tables that `SetDefaults` and
`CanBeEquipped` read from managed statics:

  DYE_ARMOR   `GameShaders.Armor.GetShaderIdFromItemId(id)`: the ordinal of the last `BindShader(id, ..)` that named the
              item, counting every bind of the armor set in call order (Initializers/DyeInitializer.cs, with the
              `LoadBasicColorDye` calls expanded and `LoadBasicColorDyes()` run where LoadArmorDyes calls it).
  DYE_HAIR    the same for `GameShaders.Hair` (LoadHairDyes runs LoadLegacyHairdyes first, then its own binds).
  VANITY_PET  `Main.vanityPet[buff] = true;` (Main.cs, the static buff sets, filled in one function).
  LIGHT_PET   `Main.lightPet[buff] = true;` (the same).
  WALL_ALLOWS_WIND  `WallID.Sets.AllowsWind = Factory.CreateBoolSet(...)` (ID/WallID.cs), the wall ids (sparse).

`ItemID.Sets.IsAMaterial` is not generated: the native recipe book computes it (`RecipeBook::materials`), and
`Main.projHook` is native too (the projectile defaults table, `aiStyle == 7`).

Output (committed; the pristine source is not):
  rust/crates/terraria_rs/src/item/lookup_table.rs   GENERATED: DYE_ARMOR, DYE_HAIR, VANITY_PET, LIGHT_PET,
                                                     WALL_ALLOWS_WIND (IdSet)

Usage: tools/gen-item-lookups.py [--check]   (--check: exit 1 if the output would change)
"""
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PRISTINE = os.path.join(ROOT, "pristine", "Terraria")
DYE_SRC = os.path.join(PRISTINE, "Initializers", "DyeInitializer.cs")
MAIN_SRC = os.path.join(PRISTINE, "Main.cs")
WALL_SRC = os.path.join(PRISTINE, "ID", "WallID.cs")
OUT = os.path.join(ROOT, "rust", "crates", "terraria_rs", "src", "item", "lookup_table.rs")

FUNC_HEAD = re.compile(r"^\t(?:private|public|internal) static void (\w+)\(")
CALL_LOAD = re.compile(r"^\t\t(\w+)\((.*)\);\s*$")
BIND = re.compile(r"GameShaders\.(Armor|Hair)\.BindShader\((-?\d+),")
PET = re.compile(r"\b(vanityPet|lightPet)\[(\d+)\] = true;")


def functions(lines):
    """Map each `static void` method name to its body lines (the lines between its braces at one tab depth)."""
    bodies, name, depth = {}, None, 0
    for line in lines:
        if name is None:
            m = FUNC_HEAD.match(line)
            if m:
                name, body, depth = m.group(1), [], 0
            continue
        if line == "\t{":
            depth += 1
            continue
        if line == "\t}":
            bodies[name] = body
            name = None
            continue
        body.append(line)
    return bodies


def split_args(text):
    return [a.strip() for a in text.split(",")] if text.strip() else []


def run(bodies, fname, binds):
    """Execute the statements of one method in order, recording every shader bind as (set, item id)."""
    for line in bodies[fname]:
        m = BIND.search(line)
        if m:
            binds.append((m.group(1), int(m.group(2))))
            continue
        if "BindShader(" in line:
            raise SystemExit(f"{fname}: a BindShader call with a non-literal id is not modelled: {line.strip()}")
        m = CALL_LOAD.match(line)
        if not m:
            continue
        callee, args = m.group(1), split_args(m.group(2))
        if callee == "LoadBasicColorDye":
            # Two overloads: (base, r, g, b, [saturation, [oldShader]]) and (base, black, bright, silver, r, g, b, ...).
            # The second id is an int literal in the four-id overload and a float (`1f`) in the base overload.
            if len(args) >= 7 and not args[1].endswith("f"):
                ids = [int(a) for a in args[:4]]
            else:
                base = int(args[0])
                ids = [base, base + 12, base + 31, base + 44]
            for item in ids:
                binds.append(("Armor", item))  # only LoadBasicColorDyes calls it, and only armor is bound there
        elif callee in bodies:
            if args:
                raise SystemExit(f"{fname}: call {callee} with arguments is not modelled")
            run(bodies, callee, binds)
        else:
            raise SystemExit(f"{fname}: unknown call {callee}")


def dye_sets(lines):
    bodies = functions(lines)
    if "LoadArmorDyes" not in bodies or "LoadHairDyes" not in bodies:
        raise SystemExit("DyeInitializer.cs: LoadArmorDyes or LoadHairDyes not found")
    armor_binds, hair_binds = [], []
    # Each set's counter runs in call order: LoadArmorDyes runs LoadBasicColorDyes first; LoadHairDyes runs
    # LoadLegacyHairdyes before its own bind.
    run(bodies, "LoadArmorDyes", armor_binds)
    run(bodies, "LoadHairDyes", hair_binds)
    armor, hair = {}, {}
    for ordinal, (kind, item) in enumerate(armor_binds, start=1):
        if kind != "Armor":
            raise SystemExit("armor set: a hair bind ran inside LoadArmorDyes")
        armor[item] = ordinal
    for ordinal, (kind, item) in enumerate(hair_binds, start=1):
        if kind != "Hair":
            raise SystemExit("hair set: an armor bind ran inside LoadHairDyes")
        hair[item] = ordinal
    return armor, hair


def pet_sets(lines):
    vanity, light = set(), set()
    for line in lines:
        for m in PET.finditer(line):
            (vanity if m.group(1) == "vanityPet" else light).add(int(m.group(2)))
    return sorted(vanity), sorted(light)


WALL_WIND = re.compile(r"public static bool\[\] AllowsWind = Factory\.CreateBoolSet\(([^)]*)\);")


def wall_wind_set(lines):
    """The wall ids of `WallID.Sets.AllowsWind` (one `CreateBoolSet` call, plain integer literals)."""
    found = [m.group(1) for line in lines for m in WALL_WIND.finditer(line)]
    if len(found) != 1:
        raise SystemExit(f"WallID.cs: expected one AllowsWind set, found {len(found)}")
    ids = [int(a) for a in split_args(found[0])]
    if not ids or len(set(ids)) != len(ids):
        raise SystemExit("AllowsWind: the id list is empty or repeats an id")
    return sorted(ids)


def id_set(name, doc, entries, default=0):
    body = ", ".join(f"({k}, {v})" for k, v in sorted(entries.items()))
    return f"/// {doc}\npub static {name}: IdSet = IdSet {{ default: {default}, entries: &[{body}] }};\n"


def render():
    with open(DYE_SRC, encoding="utf-8") as f:
        dye_lines = f.read().split("\n")
    with open(MAIN_SRC, encoding="utf-8") as f:
        main_lines = f.read().split("\n")
    with open(WALL_SRC, encoding="utf-8") as f:
        wall_lines = f.read().split("\n")
    armor, hair = dye_sets(dye_lines)
    vanity, light = pet_sets(main_lines)
    wind = wall_wind_set(wall_lines)
    if not armor or not hair or not vanity or not light:
        raise SystemExit("a lookup set came out empty: the source shape changed")
    out = [
        "//! GENERATED by tools/gen-item-lookups.py from pristine Initializers/DyeInitializer.cs (`BindShader` order) and",
        "//! Main.cs (`vanityPet` / `lightPet` fills) and ID/WallID.cs (`Sets.AllowsWind`). Do not edit (plans/59 ABI 38, step 2b).",
        "//!",
        "//! Sparse sets keyed by item or buff id, sorted, with lookups by binary search (no set is sized by a content count).",
        "",
        "#![allow(clippy::all)]",
        "",
        "use super::id_sets::IdSet;",
        "",
        id_set("DYE_ARMOR", "`GameShaders.Armor.GetShaderIdFromItemId(id)`: the bind ordinal, 0 when unbound.", armor),
        id_set("DYE_HAIR", "`GameShaders.Hair.GetShaderIdFromItemId(id)`: the bind ordinal, 0 when unbound.", hair),
        id_set("VANITY_PET", "`Main.vanityPet[buff]` (bool set, 1 for a listed buff).", {k: 1 for k in vanity}),
        id_set("LIGHT_PET", "`Main.lightPet[buff]` (bool set, 1 for a listed buff).", {k: 1 for k in light}),
        id_set("WALL_ALLOWS_WIND", "`WallID.Sets.AllowsWind[wall]` (bool set, 1 for a listed wall).", {k: 1 for k in wind}),
    ]
    return "\n".join(out)


def main():
    check = "--check" in sys.argv
    text = render()
    if check:
        try:
            with open(OUT, encoding="utf-8") as f:
                current = f.read()
        except FileNotFoundError:
            current = ""
        if current != text:
            print(f"{OUT} would change; run tools/gen-item-lookups.py", file=sys.stderr)
            return 1
        print("item lookup tables are current")
        return 0
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(text)
    print(f"wrote {OUT}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
