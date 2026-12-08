#!/usr/bin/env python3
"""Generate the projectile trail-reader table (plan 69, 7d2) from pristine source.

The snapshot's trail side table (version 4 for NPCs, version 10 for projectiles) holds `oldPos` / `oldRot` /
`oldSpriteDirection` rows for the projectiles whose draw reads them. This script finds the readers in pristine Main.cs
`DrawProjDirect` (pristine/Terraria, the line numbers plan 69 cites) and works out which (type, aiStyle) pairs can reach
each one, the way tools/gen-npc-trail-readers.py does for NPCs (its brace and block scan is reused):

- a reader is a line of `DrawProjDirect` that names `proj.oldPos`, `proj.oldRot` or `proj.oldSpriteDirection`, or that
  calls (with `proj`) a method of Main.cs whose body reads them (directly or through another such method, to a fixed
  point: `DrawProj_*`, `DrawProjWithStarryTrail`, `DrawKite`, `DrawTrail`, `DrawMultisegmentPet`, ...), or that calls a
  vertex-strip drawer (`<x>.Draw(proj`: MagicMissileDrawer, EmpressBladeDrawer, FinalFractalHelper, ...);
- the enclosing `if` / `else if` / `else` chains and `switch` case groups give the reader's guard; `proj.type` and
  `proj.aiStyle` comparisons are evaluated, any other condition is unknown (Kleene logic: it cannot exclude a pair);
- the guard is evaluated over every type (`ProjectileID.Count`) and every aiStyle 0 .. the largest one the source
  names (+1 for "any other"), so the packer can use the instance's `aiStyle` (some AIs change it at runtime);
- a reader that no type or aiStyle condition restricts is an error.

Output (both from the same set):
- csharp/common/PortDiag/ProjTrailReaders.g.cs (the C# packer's predicate, SimHost.PackTrails; and the developer names
  of `Projectile.GetLastPrismHue` / `GetFairyQueenWeaponsColorFull`, the player side table's `name_id`);
- rust/crates/trs_present/src/proj_trail_readers.rs (the same predicate and names for the presentation side).

    tools/gen-proj-trail-readers.py           write both files
    tools/gen-proj-trail-readers.py --check   exit 1 if either file on disk differs
"""
import importlib.util
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
_spec = importlib.util.spec_from_file_location("gntr", os.path.join(HERE, "gen-npc-trail-readers.py"))
gntr = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(gntr)

PRISTINE = os.path.join(ROOT, "pristine", "Terraria")
MAIN_SRC = os.path.join(PRISTINE, "Main.cs")
PROJ_SRC = os.path.join(PRISTINE, "Projectile.cs")
IDS = os.path.join(PRISTINE, "ID", "ProjectileID.cs")
CS_OUT = os.path.join(ROOT, "csharp", "common", "PortDiag", "ProjTrailReaders.g.cs")
RUST_OUT = os.path.join(ROOT, "rust", "crates", "trs_present", "src", "proj_trail_readers.rs")

DRAW_HEADER = "public void DrawProjDirect(Projectile proj, Player overridePlayer = null)"
TRAIL = r"\bproj\.(?:oldPos|oldRot|oldSpriteDirection)\b"
T, F, U = True, False, None


def side_kind(text):
    text = text.replace(" ", "")
    if text in ("proj.type", "type"):
        return ("type", None)
    if text in ("proj.aiStyle", "aiStyle"):
        return ("aistyle", None)
    if re.fullmatch(r"\d+", text):
        return ("num", int(text))
    return ("other", None)


# The NPC generator's condition parser and block scan read `side_kind` from their module: point them at the
# projectile's names.
gntr.side_kind = side_kind


def id_sets():
    """The per-type bool sets DrawProjDirect's conditions name, as type lists (pristine ProjectileID.cs)."""
    text = open(IDS, encoding="utf-8").read()
    sets = {}
    for name in ("IsAGolfBall", "IsAPhaseblade"):
        m = re.search(r"public static bool\[\] %s = Factory\.CreateBoolSet\(false, ([\d, ]+)\);" % name, text)
        sets[name] = sorted({int(x) for x in m.group(1).split(",")})
    m = re.search(r"public static int\[\] DespawnItemIcon = Factory\.CreateIntSet\(0, ([\d, ]+)\);", text)
    nums = [int(x) for x in m.group(1).split(",")]
    sets["DespawnItemIcon"] = sorted(nums[0::2])
    return sets


_SETS = id_sets()
_condition_tree = gntr.condition_tree


def condition_tree(text):
    """A set lookup on the type (`ProjectileID.Sets.IsAGolfBall[proj.type]`, the DespawnItemIcon local `num11 != 0`)
    becomes the type comparisons it stands for, so the guard can be evaluated per type."""
    def ors(name):
        return "(" + " || ".join("proj.type == %d" % t for t in _SETS[name]) + ")"
    for name in ("IsAGolfBall", "IsAPhaseblade"):
        text = re.sub(r"ProjectileID\.Sets\.%s\[proj\.type\]" % name, ors(name), text)
    text = re.sub(r"\bnum11\s*!=\s*0\b", ors("DespawnItemIcon"), text)
    return _condition_tree(text)


gntr.condition_tree = condition_tree


def evaluate(node, t, a):
    kind = node[0]
    if kind == "and":
        return gntr.k_and([evaluate(c, t, a) for c in node[1]])
    if kind == "or":
        return gntr.k_or([evaluate(c, t, a) for c in node[1]])
    if kind == "not":
        return gntr.k_not(evaluate(node[1], t, a))
    if kind == "const":
        return node[1]
    if kind == "cmp":
        _, op, left, right = node
        if left[0] == "num" and right[0] != "num":
            left, right = right, left
            op = {"<": ">", ">": "<", "<=": ">=", ">=": "<="}.get(op, op)
        if right[0] != "num" or left[0] not in ("type", "aistyle"):
            return U
        v = t if left[0] == "type" else a
        if v is None:
            return U
        k = right[1]
        return {"==": v == k, "!=": v != k, "<": v < k, ">": v > k, "<=": v <= k, ">=": v >= k}[op]
    return U


def mentions(node, kind):
    if node[0] in ("and", "or"):
        return any(mentions(c, kind) for c in node[1])
    if node[0] == "not":
        return mentions(node[1], kind)
    return node[0] == "cmp" and kind in (node[2][0], node[3][0])


def pairs_of(guard, n_types, max_a):
    """The (type, aiStyle) pairs the guard may admit. A guard without aiStyle comparisons is evaluated once per type,
    one without type comparisons once per aiStyle (the same result as the full product, faster)."""
    all_a = range(max_a + 2)
    has_t, has_a = mentions(guard, "type"), mentions(guard, "aistyle")
    if not has_a:
        return {(t, a) for t in range(n_types) if evaluate(guard, t, None) is not F for a in all_a}
    if not has_t:
        return {(t, a) for a in all_a if evaluate(guard, None, a) is not F for t in range(n_types)}
    out = set()
    for t in range(n_types):
        if evaluate(guard, t, None) is F:
            continue
        out |= {(t, a) for a in all_a if evaluate(guard, t, a) is not F}
    return out


def method_bodies(lines):
    """name -> (first, last) line of each method of Main.cs (a tab-indented header and its closing `\t}`)."""
    out = {}
    for i, l in enumerate(lines):
        m = re.match(r"\t(?:public|private|internal|protected)[\w\s<>\[\],.?]*?\s(\w+)\(", l)
        if not m or l.rstrip().endswith(";"):
            continue
        end = next((j for j in range(i + 1, len(lines)) if lines[j] == "\t}"), None)
        if end is not None and m.group(1) not in out:
            out[m.group(1)] = (i + 1, end + 1)
    return out


def reader_methods(lines, bodies):
    """The Main.cs methods whose body reads a projectile's trail, directly or through another such method called with
    the projectile (to a fixed point)."""
    texts = {n: "\n".join(lines[a - 1:b]) for n, (a, b) in bodies.items()}
    found = {n for n, x in texts.items() if re.search(r"\.(?:oldPos|oldRot|oldSpriteDirection)\b", x) and re.search(r"\bProjectile\b", lines[bodies[n][0] - 1])}
    while True:
        more = {n for n, x in texts.items() if n not in found and re.search(r"\bProjectile\b", lines[bodies[n][0] - 1])
                and any(re.search(r"\b%s\(proj\b" % re.escape(r), x) for r in found)}
        if not more:
            return found
        found |= more


def type_count():
    text = open(IDS, encoding="utf-8").read()
    return int(re.search(r"public static readonly short Count = (\d+);", text).group(1))


def max_ai_style():
    k = 0
    for path in (MAIN_SRC, PROJ_SRC):
        for m in re.finditer(r"aiStyle\s*(?:==|!=|=)\s*(\d+)", open(path, encoding="utf-8").read()):
            k = max(k, int(m.group(1)))
    return k


def dev_names():
    """The owner names `Projectile.GetFairyQueenWeaponsColorFull` and `GetLastPrismHue` switch on, in source order
    (first seen first); the player side table carries the owner's index into this list + 1 (0: none of them)."""
    lines = open(PROJ_SRC, encoding="utf-8").read().split("\n")
    names = []
    for header in ("public static Color GetFairyQueenWeaponsColorFull(", "public float GetLastPrismHue("):
        start = next(i for i, l in enumerate(lines) if header in l)
        end = next(j for j in range(start + 1, len(lines)) if lines[j] == "\t}")
        for l in lines[start:end + 1]:
            for m in re.finditer(r'case "([^"]+)":', l):
                if m.group(1) not in names:
                    names.append(m.group(1))
    return names


def collect():
    lines = open(MAIN_SRC, encoding="utf-8").read().split("\n")
    bodies = method_bodies(lines)
    first, last = bodies["DrawProjDirect"]
    if DRAW_HEADER not in lines[first - 1]:
        raise SystemExit("DrawProjDirect header not found at line %d" % first)
    readers_m = reader_methods(lines, bodies)
    calls = re.compile(r"\b(%s)\(proj\b" % "|".join(sorted(re.escape(n) for n in readers_m if n != "DrawProjDirect")))
    strip = re.compile(r"\b\w+\.Draw\(proj\b|default\(\w+\)\.Draw\(proj\b")
    readers = []

    def on_line(no, s, stack):
        if re.search(TRAIL, s) or calls.search(s) or strip.search(s):
            readers.append((no, s, gntr.guard_of(stack)))

    gntr.scan_region(lines, first + 1, last, {}, on_line, pattern=TRAIL + r"|\(proj\b")
    n_types, max_a = type_count(), max_ai_style()
    pairs = set()
    report = []
    for no, s, guard in readers:
        mine = pairs_of(guard, n_types, max_a)
        if len(mine) == n_types * (max_a + 2):
            raise SystemExit("line %d: reader not restricted by a type or aiStyle condition: %s" % (no, s))
        report.append((no, len(mine)))
        pairs |= mine
    all_a = range(max_a + 2)
    types = sorted(t for t in range(n_types) if all((t, a) in pairs for a in all_a))
    styles = sorted(a for a in all_a if all((t, a) in pairs for t in range(n_types)))
    rest = sorted((t, a) for (t, a) in pairs if t not in types and a not in styles)
    return types, styles, rest, max_a, readers_m, report


def render_cs(types, styles, rest, max_a, names):
    def rows(xs, per):
        return ["\t\t" + ", ".join(str(x) for x in xs[i:i + per]) + "," for i in range(0, len(xs), per)]
    out = [
        "// GENERATED by tools/gen-proj-trail-readers.py from pristine Main.cs (DrawProjDirect and the methods it calls with",
        "// the projectile) and Projectile.cs. Do not edit by hand (plan 69, 7d2). The projectiles whose draw reads oldPos,",
        "// oldRot or oldSpriteDirection: the snapshot's trail side table (SimHost.PackTrails) gives a row to each active",
        "// projectile for which IsReader(type, aiStyle) holds (the instance's aiStyle; aiStyle %d stands for any larger one)." % (max_a + 1),
        "using System.Collections.Generic;",
        "",
        "namespace Terraria.PortDiag;",
        "",
        "internal static class ProjTrailReaders",
        "{",
        "\t/// <summary>%d types that read their trail whatever their aiStyle.</summary>" % len(types),
        "\tinternal static readonly HashSet<int> Types = new HashSet<int>",
        "\t{",
    ] + rows(types, 12) + [
        "\t};",
        "",
        "\t/// <summary>%d aiStyles whose draw reads the trail whatever the type.</summary>" % len(styles),
        "\tinternal static readonly HashSet<int> AiStyles = new HashSet<int>",
        "\t{",
    ] + rows(styles, 12) + [
        "\t};",
        "",
        "\t/// <summary>%d further (type, aiStyle) pairs, as type * 1000 + aiStyle.</summary>" % len(rest),
        "\tinternal static readonly HashSet<int> Pairs = new HashSet<int>",
        "\t{",
    ] + rows([t * 1000 + a for t, a in rest], 12) + [
        "\t};",
        "",
        "\tinternal static bool IsReader(int type, int aiStyle)",
        "\t{",
        "\t\tint a = aiStyle < 0 || aiStyle > %d ? %d : aiStyle;" % (max_a, max_a + 1),
        "\t\treturn Types.Contains(type) || AiStyles.Contains(a) || Pairs.Contains(type * 1000 + a);",
        "\t}",
        "",
        "\t/// <summary>The owner names of Projectile.GetFairyQueenWeaponsColorFull and GetLastPrismHue; the player side table's",
        "\t/// NameId is the index + 1 (0: none).</summary>",
        "\tinternal static readonly string[] DevNames =",
        "\t{",
    ] + ["\t\t\"%s\"," % n for n in names] + [
        "\t};",
        "",
        "\tinternal static byte NameId(string name)",
        "\t{",
        "\t\tint i = System.Array.IndexOf(DevNames, name);",
        "\t\treturn (byte)(i + 1);",
        "\t}",
        "}",
        "",
    ]
    return "\n".join(out)


def render_rust(types, styles, rest, max_a, names):
    def rows(xs, per):
        return ["    " + ", ".join(xs[i:i + per]) + "," for i in range(0, len(xs), per)]
    out = [
        "//! Generated by tools/gen-proj-trail-readers.py from pristine Main.cs (DrawProjDirect and the methods it calls with",
        "//! the projectile) and Projectile.cs. Do not edit. The projectiles whose draw reads `oldPos`, `oldRot` or",
        "//! `oldSpriteDirection` (plan 69, 7d2): the same predicate as ProjTrailReaders.g.cs on the C# side, which gives",
        "//! them their rows in the snapshot's trail side table.",
        "",
        "/// The largest `aiStyle` the source names; any larger one is treated as `MAX_AI_STYLE + 1`.",
        "pub const MAX_AI_STYLE: i32 = %d;" % max_a,
        "",
        "/// Types that read their trail whatever their `aiStyle`.",
        "pub const PROJ_TRAIL_TYPES: [u16; %d] = [" % len(types),
    ] + rows([str(t) for t in types], 16) + [
        "];",
        "",
        "/// `aiStyle`s whose draw reads the trail whatever the type.",
        "pub const PROJ_TRAIL_AI_STYLES: [u16; %d] = [" % len(styles),
    ] + rows([str(a) for a in styles], 16) + [
        "];",
        "",
        "/// Further (type, aiStyle) pairs, sorted.",
        "pub const PROJ_TRAIL_PAIRS: [(u16, u16); %d] = [" % len(rest),
    ] + rows(["(%d, %d)" % p for p in rest], 8) + [
        "];",
        "",
        "/// True when the draw of a projectile of type `t` with the instance's `aiStyle` `a` can read its trail.",
        "pub fn is_trail_reader(t: i32, a: i32) -> bool {",
        "    let a = if !(0..=MAX_AI_STYLE).contains(&a) { MAX_AI_STYLE + 1 } else { a };",
        "    let (Ok(t16), Ok(a16)) = (u16::try_from(t), u16::try_from(a)) else { return false };",
        "    PROJ_TRAIL_TYPES.binary_search(&t16).is_ok() || PROJ_TRAIL_AI_STYLES.binary_search(&a16).is_ok() || PROJ_TRAIL_PAIRS.binary_search(&(t16, a16)).is_ok()",
        "}",
        "",
        "/// The owner names `Projectile.GetFairyQueenWeaponsColorFull` and `GetLastPrismHue` switch on; the player side",
        "/// table's `name_id` is the index + 1 (0: none of them).",
        "pub const DEV_NAMES: [&str; %d] = [" % len(names),
    ] + ["    \"%s\"," % n for n in names] + [
        "];",
        "",
        "/// The name of a `name_id`, `None` for 0 or out of range.",
        "pub fn dev_name(name_id: u8) -> Option<&'static str> {",
        "    (name_id as usize).checked_sub(1).and_then(|i| DEV_NAMES.get(i).copied())",
        "}",
        "",
        "#[cfg(test)]",
        "mod tests {",
        "    use super::*;",
        "",
        "    #[test]",
        "    fn known_readers_and_non_readers() {",
        "        assert!(is_trail_reader(34, 0)); // FlameLashDrawer (Main.cs 28707)",
        "        assert!(is_trail_reader(5000, 160)); // aiStyle 160: DrawKite reads the trail",
        "        assert!(!is_trail_reader(1, 999)); // an aiStyle beyond the source's is \"any other\", never a reader by itself",
        "        assert!(!is_trail_reader(1, 1)); // the wooden arrow",
        "        assert!(!is_trail_reader(-1, 0));",
        "        assert_eq!(dev_name(1), Some(DEV_NAMES[0]));",
        "        assert_eq!(dev_name(0), None);",
        "    }",
        "}",
        "",
    ]
    return "\n".join(out)


def main():
    types, styles, rest, max_a, methods, report = collect()
    names = dev_names()
    out_cs = render_cs(types, styles, rest, max_a, names)
    out_rs = render_rust(types, styles, rest, max_a, names)
    summary = "%d readers (methods: %s); %d types, %d aiStyles, %d pairs; %d dev names" % (
        len(report), ", ".join(sorted(methods)), len(types), len(styles), len(rest), len(names))
    if "--check" in sys.argv:
        bad = [p for p, x in ((CS_OUT, out_cs), (RUST_OUT, out_rs)) if not os.path.exists(p) or open(p, encoding="utf-8").read() != x]
        if bad:
            print("differs: " + ", ".join(bad))
            sys.exit(1)
        print("up to date: " + summary)
        return
    if "--report" in sys.argv:
        for no, n in report:
            print("line %d: %d (type, aiStyle) pairs" % (no, n))
    for p, x in ((CS_OUT, out_cs), (RUST_OUT, out_rs)):
        with open(p, "w", encoding="utf-8") as f:
            f.write(x)
    print("wrote " + summary)


if __name__ == "__main__":
    main()
