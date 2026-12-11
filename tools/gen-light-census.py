#!/usr/bin/env python3
"""Plan 69, 7g6 s1: the census of vanilla's `Lighting.AddLight` call sites.

Reads the pristine C# tree (read only), finds every call of `AddLight(` that is a source site (not an overload
declaration or a forwarding call inside `Lighting`, `LightingEngine`, `ILightingEngine`, `LegacyLighting`), names
the enclosing method, and assigns:

- a group (by file and method): the entity kind or the call's family;
- a class: (a) already reaches the client, (b) computable at presentation time from the tile grid and the clock,
  (c) needs wiring from the simulation (or a presentation caller that runs per frame).

Usage: tools/gen-light-census.py [pristine-root] [--tsv OUT] [--counts]
Prints the group table; with --tsv writes one row per site (file, line, method, group, class, call text).
"""
import os
import re
import sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "pristine", "Terraria")

# Files that define or forward the AddLight overloads (not sources).
OVERLOAD_FILES = {
    "Lighting.cs",
    "Graphics/Light/LightingEngine.cs",
    "Graphics/Light/ILightingEngine.cs",
    "Graphics/Light/LegacyLighting.cs",
}

# (a) the sites that already reach the client by the port's paths (see plan 69 7g6 s0 and the s1 forwarding audit).
CLASS_A_FILES = {"Dust.cs": "dust update", "Gore.cs": "gore update"}

METHOD_RE = re.compile(
    r"^\s*(?:public|private|internal|protected|static|override|virtual|async|unsafe|new|\s)*"
    r"(?:[\w<>\[\],.?]+\s+)+(\w+)\s*\([^;]*$"
)
CALL_RE = re.compile(r"\bAddLight\s*\(")
DECL_RE = re.compile(r"\bvoid\s+AddLight\s*\(|\bAddLight\s*\([^)]*\)\s*;?\s*$")


def enclosing_method(lines, idx):
    """Walks up to the nearest line that opens a method at one or two tabs of indentation."""
    for k in range(idx, -1, -1):
        s = lines[k]
        if not s.startswith("\t") or s.startswith("\t\t\t"):
            continue
        if s.lstrip().startswith(("if", "for", "while", "switch", "else", "return", "case", "using", "foreach", "lock")):
            continue
        m = METHOD_RE.match(s)
        if m and "=" not in s.split("(")[0]:
            return m.group(1)
    return "?"


def group_of(rel, method, text):
    base = os.path.basename(rel)
    if base == "Dust.cs":
        return "dust", "update" if method == "UpdateDust" else "dust-" + method
    if base == "Gore.cs":
        return "gore", method
    if base == "Projectile.cs":
        if method.startswith("AI_") or method in ("AI", "ProjLight", "AI_067_FreakingPirates"):
            return "projectile", "AI and helpers"
        return "projectile", "AI and helpers (" + method + ")"
    if base == "NPC.cs":
        return "npc", "AI and helpers"
    if base == "WorldItem.cs":
        return "item", method
    if base == "Player.cs":
        return "player", method
    if base == "Mount.cs":
        return "mount", method
    if base == "Main.cs":
        return "projectile-draw" if method == "DrawProjDirect" else "main", method
    if base == "TileDrawing.cs":
        return "tree-tops", method
    if base == "WaterfallManager.cs":
        return "waterfall", method
    if "Leashed" in rel:
        return "leashed-critter", base.replace(".cs", "")
    if base == "DelegateMethods.cs":
        return "tile-line-callback", method
    if base == "ParticleOrchestrator.cs":
        return "particle-spawn", method
    if base in ("StormLightningParticle.cs", "GasParticle.cs", "BloodyExplosionParticle.cs"):
        return "particle-renderer", method
    if base == "VoidLensHelper.cs" or base == "PotionOfReturnGateHelper.cs":
        return "helper", method
    if base == "ArmorSetBonuses.cs":
        return "armour-set", method
    if base == "SpreadLightOpen_StopForSolids" or method.startswith("SpreadLight"):
        return "tile-line-callback", method
    return "other", method


def classify(rel, method, group):
    base = os.path.basename(rel)
    if base in CLASS_A_FILES:
        return "a"
    if group == "projectile-draw":
        return "a"
    if group in ("tree-tops", "waterfall"):
        return "b"
    return "c"


def census(root):
    rows = []
    for dp, _, files in os.walk(root):
        for f in files:
            if not f.endswith(".cs"):
                continue
            path = os.path.join(dp, f)
            rel = os.path.relpath(path, root).replace(os.sep, "/")
            if rel in OVERLOAD_FILES:
                continue
            with open(path, encoding="utf-8-sig", errors="replace") as fh:
                lines = fh.read().split("\n")
            for i, s in enumerate(lines):
                if not CALL_RE.search(s):
                    continue
                if DECL_RE.search(s) and ("void" in s or s.strip().endswith(")") and "=>" not in s and ";" not in s):
                    # a declaration line, not a call
                    if "void AddLight" in s or re.search(r"public\s+\w+\s+AddLight", s):
                        continue
                if "void AddLight" in s:
                    continue
                method = enclosing_method(lines, i)
                group, sub = group_of(rel, method, s)
                rows.append((rel, i + 1, method, group, sub, classify(rel, method, group), s.strip()))
    return rows


def main(argv):
    root = ROOT
    tsv = None
    args = list(argv[1:])
    if "--tsv" in args:
        k = args.index("--tsv")
        tsv = args[k + 1]
        del args[k:k + 2]
    if args:
        root = args[0]
    rows = census(root)
    if tsv:
        with open(tsv, "w", encoding="utf-8") as fh:
            fh.write("file\tline\tmethod\tgroup\tsub\tclass\ttext\n")
            for r in rows:
                fh.write("\t".join(str(x) for x in r) + "\n")
    by_class = {}
    for r in rows:
        by_class[r[5]] = by_class.get(r[5], 0) + 1
    by_group = {}
    for r in rows:
        key = (r[3], r[4] if r[3] in ("dust", "gore") else r[4])
        by_group[key] = by_group.get(key, 0) + 1
    by_file = {}
    for r in rows:
        by_file[r[0]] = by_file.get(r[0], 0) + 1
    print(f"AddLight source sites: {len(rows)}")
    print("by class: " + ", ".join(f"({k}) {by_class.get(k, 0)}" for k in ("a", "b", "c")))
    print("\nby group:")
    for (g, sub), n in sorted(by_group.items(), key=lambda kv: (-kv[1], kv[0])):
        print(f"  {n:4d}  {g:18s} {sub}")
    print("\nby file:")
    for f, n in sorted(by_file.items(), key=lambda kv: (-kv[1], kv[0])):
        print(f"  {n:4d}  {f}")
    unknown = [r for r in rows if r[2] == "?"]
    print(f"\nsites with no enclosing method found: {len(unknown)}")
    for r in unknown[:20]:
        print(f"  {r[0]}:{r[1]}: {r[6]}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
