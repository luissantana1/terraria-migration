#!/usr/bin/env python3
"""Generate the item defaults table (plans/59-item-module-roadmap.md, D3, I36-001, step 2b).

Pristine `Item.SetDefaults(type)` runs one of `SetDefaults1..5` (chosen by id range, after the food check), then a list
of type-specific post-steps. This script reads the pristine source (plain file reads: no game run, no oracle) and turns
the statements of the five `SetDefaultsN` methods into an op tree that the Rust interpreter (`item::defaults`) runs:

  Set(field, expr)          `field = expr;` / `field op= expr;` / `field++;` on an `ItemRecord` field
  Sound(id, style) / None   `UseSound = SoundID.X;` / `UseSound = null;` (a reference field, kept out of the record)
  Switch(cases, default)    `switch (type)` with int labels
  If(cond, then, else)      `if (expr) { .. } else { .. }`
  Return                    `return;` at the top level of a SetDefaultsN call
  Raw(id)                   anything else: the statement's text is kept and the strict interpreter refuses it

Expressions (`Expr`) cover C# int/float arithmetic, comparisons, `&&`/`||`/`!`, casts to the integer and float types,
`type`, record fields, literal and named ID constants (`ItemID`, `TileID`, `AmmoID`, `ItemRarityColor`, `ProjectileID`),
the pure functions `sellPrice` / `buyPrice`, and the readonly price fields of Item (`shadowOrbPrice`, ...).

Helper methods of Item (`DefaultToPlaceableTile`, `SetShopValues`, ...) are inlined at generation time, with their
parameters bound to the call's argument expressions (defaults and named arguments respected, overloads chosen by arity
and by a cast on the first argument). A helper body that contains `return;`, or a call whose argument is not `type`
for the `SetDefaultsN` family, stays Raw.

Outputs (committed; the decompiled source is not):
  rust/crates/terraria_rs/src/item/defaults_table.rs   GENERATED: ITEM_DEFAULT_OPS, RAW_TEXT, read/set_item_field

Usage: tools/gen-item-defaults.py [--check] [-v]   (--check: exit 1 if the output would change; -v lists Raw statements)
"""
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PRISTINE = os.path.join(os.path.dirname(ROOT), "terraria-reference", "decompiled-pristine", "Terraria")
ITEM_CS = os.path.join(PRISTINE, "Item.cs")
RECORD_RS = os.path.join(ROOT, "rust", "crates", "terraria_rs", "src", "item_record.rs")
OUT = os.path.join(ROOT, "rust", "crates", "terraria_rs", "src", "item", "defaults_table.rs")
SETS_OUT = os.path.join(ROOT, "rust", "crates", "terraria_rs", "src", "item", "id_sets.rs")
PREFIX_OUT = os.path.join(ROOT, "rust", "crates", "terraria_rs", "src", "item", "prefix_table.rs")
VARIANT_OUT = os.path.join(ROOT, "rust", "crates", "terraria_rs", "src", "item", "variant_table.rs")
PREFIX_SRC = os.path.join(PRISTINE, "GameContent", "Prefixes", "PrefixLegacy.cs")
PREFIX_ID_SRC = os.path.join(PRISTINE, "ID", "PrefixID.cs")

SET_METHODS = ["SetDefaults1", "SetDefaults2", "SetDefaults3", "SetDefaults4", "SetDefaults5"]
CAST_TYPES = {"ushort", "sbyte", "byte", "short", "int", "float", "double", "long", "uint", "ulong"}
CONST_CLASSES = ["ItemID", "TileID", "AmmoID", "ProjectileID", "ItemRarityColor"]
INLINE_DEPTH_MAX = 4
LOCAL_SLOTS = [0]
# `public static int CommonMaxStack = 9999;` (Item.cs line 85). Never assigned again in pristine (checked at run time).
COMMON_MAX_STACK = 9999
CALL_FNS = {"sellPrice": "Sell", "buyPrice": "Buy"}


class Unsupported(Exception):
    pass


# ---------------------------------------------------------------- source tables

def load_record_fields():
    """C# name -> (rust name, rust type, C# type), and the ordered rust field names."""
    text = open(RECORD_RS, encoding="utf-8").read()
    fields = {}
    pat = re.compile(r"/// `(\w+) \((\w+)\)`\n\s*pub (\w+): ([\w\d]+),")
    for m in pat.finditer(text):
        fields[m.group(1)] = (m.group(3), m.group(4), m.group(2))
    # The record's native-only extension slot (I36-002) has no managed field: it is not in the defaults table's order.
    managed = {v[0] for v in fields.values()}
    order = [m.group(1) for m in re.finditer(r"pub (\w+): ([\w\d]+),", text) if m.group(1) in managed]
    return fields, order


def load_constants():
    """'Class.Name' -> int (ID classes and ItemRarityColor), and the SoundID names (a sound is kept by name)."""
    consts = {}
    dups = 0
    for cls in ["ItemID", "TileID", "AmmoID", "ProjectileID"]:
        path = os.path.join(PRISTINE, "ID", cls + ".cs")
        if not os.path.exists(path):
            continue
        pat = re.compile(r"^\tpublic (?:static )?(?:const |static readonly )?(?:int|ushort|short|byte|sbyte) (\w+) = (-?\d+);")
        for line in open(path, encoding="utf-8"):
            m = pat.match(line.rstrip("\n"))
            if m:
                key = cls + "." + m.group(1)
                if key in consts and consts[key] != int(m.group(2)):
                    dups += 1
                consts[key] = int(m.group(2))
    enum_path = os.path.join(PRISTINE, "Enums", "ItemRarityColor.cs")
    value = -1
    inside = False
    for line in open(enum_path, encoding="utf-8"):
        if line.startswith("public enum ItemRarityColor"):
            inside = True
            continue
        if not inside:
            continue
        m = re.match(r"^\t(\w+)(?: = (-?\d+))?,", line)
        if m:
            value = int(m.group(2)) if m.group(2) is not None else value + 1
            consts["ItemRarityColor." + m.group(1)] = value
        if line.startswith("}"):
            break
    sounds = {}
    sp = os.path.join(PRISTINE, "ID", "SoundID.cs")
    pat = re.compile(r"^\tpublic static readonly LegacySoundStyle (\w+) = ")
    for line in open(sp, encoding="utf-8"):
        m = pat.match(line)
        if m:
            sounds["SoundID." + m.group(1)] = None
    return consts, sounds, dups


def load_item_methods(lines):
    """Methods of Item at one-tab indentation: name -> list of overloads (params, body start, body end)."""
    methods = {}
    sig = re.compile(r"^\t(?:public|private|internal) (?:static )?void (\w+)\((.*)\)\s*$")
    i = 0
    while i < len(lines):
        m = sig.match(lines[i])
        if m:
            params = []
            ptext = m.group(2).strip()
            if ptext:
                for p in split_top(ptext):
                    p = p.strip()
                    default = None
                    if "=" in p:
                        p, d = p.split("=", 1)
                        default = d.strip()
                    parts = p.split()
                    params.append((parts[0], parts[1], default))
            j = i + 1
            while lines[j].strip() != "{":
                j += 1
            end = block_close(lines, j)
            methods.setdefault(m.group(1), []).append({"params": params, "body": (j + 1, end)})
            i = end + 1
            continue
        i += 1
    return methods


def split_top(text):
    out, depth, cur = [], 0, ""
    for ch in text:
        if ch in "([":
            depth += 1
        elif ch in ")]":
            depth -= 1
        if ch == "," and depth == 0:
            out.append(cur)
            cur = ""
        else:
            cur += ch
    if cur.strip():
        out.append(cur)
    return out


def block_close(lines, i):
    """Index of the line that closes the first '{' block at or after line i."""
    depth = 0
    opened = False
    for k in range(i, len(lines)):
        depth += lines[k].count("{") - lines[k].count("}")
        if lines[k].count("{"):
            opened = True
        if opened and depth == 0:
            return k
    raise SystemExit(f"unbalanced block at line {i + 1}")


def load_override_sets(consts):
    """ItemID.Sets `bool?[]` overrides (`Factory.CreateCustomSet<bool?>(null, new object[N] { (short)id, value, ... })`):
    name -> entries sorted by id, each (id, 0|1). An entry is `Some(value)`; a missing id is `None`."""
    lines = open(os.path.join(PRISTINE, "ID", "ItemID.cs"), encoding="utf-8").read().split("\n")
    start = next(i for i, l in enumerate(lines) if l.startswith("\tpublic class Sets"))
    end = next(i for i in range(start + 1, len(lines)) if lines[i] == "\t}")
    out = {}
    i = start + 1
    while i < end:
        if not lines[i].startswith("\t\tpublic static bool?[] "):
            i += 1
            continue
        text = lines[i].strip()
        j = i
        while not text.endswith(";"):
            j += 1
            text += " " + lines[j].strip()
        i = j + 1
        m = re.match(r"^public static bool\?\[\] (\w+) = Factory\.CreateCustomSet<bool\?>\(null, new object\[\d+\]\s*(?:\{(.*)\})?\);$", text)
        if not m:
            raise SystemExit(f"unrecognised bool? set: {text[:120]}")
        toks = [t.strip() for t in (m.group(2) or "").split(",") if t.strip()]
        if len(toks) % 2:
            raise SystemExit(f"odd override literal list in {m.group(1)}")
        last = {}
        for k in range(0, len(toks), 2):
            mm = re.match(r"^\(short\)(-?\d+)$", toks[k])
            if not mm or toks[k + 1] not in ("true", "false"):
                raise SystemExit(f"unrecognised override entry {toks[k]} {toks[k + 1]} in {m.group(1)}")
            last[int(mm.group(1))] = 1 if toks[k + 1] == "true" else 0
        out[m.group(1)] = sorted(last.items())
    return out


def load_id_sets(consts):
    """ItemID.Sets bool and int sets: name -> (kind, default, entries) with entries sorted by id (last write wins)."""
    lines = open(os.path.join(PRISTINE, "ID", "ItemID.cs"), encoding="utf-8").read().split("\n")
    start = next(i for i, l in enumerate(lines) if l.startswith("\tpublic class Sets"))
    end = next(i for i in range(start + 1, len(lines)) if lines[i] == "\t}")
    out = {}
    skipped = []
    i = start + 1
    while i < end:
        if not lines[i].startswith("\t\tpublic static "):
            i += 1
            continue
        text = lines[i].strip()
        j = i
        while not text.endswith(";"):
            j += 1
            text += " " + lines[j].strip()
        i = j + 1
        m = re.match(r"^public static (bool|int)\[\] (\w+) = Factory\.Create(Bool|Int)Set\((.*)\);$", text)
        if not m:
            continue
        kind, name = m.group(1), m.group(2)
        args = [a.strip() for a in split_top(m.group(4))] if m.group(4).strip() else []
        default = (0 if kind == "bool" else -1)
        if args and args[0] in ("true", "false"):
            default = 1 if args[0] == "true" else 0
            args = args[1:]
        elif args and re.match(r"^-?\d+$", args[0]) and kind == "int":
            default = int(args[0])
            args = args[1:]
        vals = []
        ok = True
        for a in args:
            if re.match(r"^-?\d+$", a):
                vals.append(int(a))
            elif ("ItemID." + a) in consts:
                vals.append(consts["ItemID." + a])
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
        entries = sorted((k, v) for k, v in last.items() if v != default)
        out[name] = (kind, default, entries)
    return out, skipped


def load_prefix_tables(consts):
    """PrefixLegacy.ItemSets (bool sets, like ItemID.Sets) and PrefixLegacy.Prefixes (int arrays, literal lists)."""
    lines = open(PREFIX_SRC, encoding="utf-8").read().split("\n")
    sets = {}
    arrays = {}
    skipped = []
    i = 0
    while i < len(lines):
        l = lines[i]
        if l.startswith("\t\tpublic static int[] ") and "= new int[" in l:
            m = re.match(r"^\t\tpublic static int\[\] (\w+) = new int\[(\d+)\]", l)
            name, n = m.group(1), int(m.group(2))
            j = i
            text = l
            while "};" not in lines[j]:
                j += 1
                text += " " + lines[j].strip()
            body = text[text.index("{") + 1:text.rindex("}")]
            vals = [int(x) for x in re.findall(r"-?\d+", body)]
            if len(vals) != n:
                raise SystemExit(f"{name}: {len(vals)} values for new int[{n}]")
            arrays[name] = vals
            i = j + 1
            continue
        if l.startswith("\t\tpublic static bool[] "):
            text = l.strip()
            j = i
            while not text.endswith(";"):
                j += 1
                text += " " + lines[j].strip()
            m = re.match(r"^public static bool\[\] (\w+) = Factory\.CreateBoolSet\((.*)\);$", text)
            if m:
                args = [a.strip() for a in split_top(m.group(2))] if m.group(2).strip() else []
                default = 0
                if args and args[0] in ("true", "false"):
                    default = 1 if args[0] == "true" else 0
                    args = args[1:]
                vals = [int(a) for a in args if re.match(r"^-?\d+$", a)]
                if len(vals) != len(args):
                    skipped.append(m.group(1))
                else:
                    last = {}
                    for v in vals:
                        last[v] = 1 - default
                    sets[m.group(1)] = ("bool", default, sorted((k, v) for k, v in last.items() if v != default))
            i = j + 1
            continue
        i += 1
    # PrefixID.Sets (ID/PrefixID.cs): bool sets, named PREFIX_SET_ID_*
    for line in open(PREFIX_ID_SRC, encoding="utf-8"):
        m = re.match(r"^\t\tpublic static bool\[\] (\w+) = Factory\.CreateBoolSet\((.*)\);$", line.rstrip("\n"))
        if m:
            vals = [int(a.strip()) for a in m.group(2).split(",")] if m.group(2).strip() else []
            sets["ID_" + m.group(1)] = ("bool", 0, sorted({v: 1 for v in vals}.items()))
    return sets, arrays, skipped


MULT_FIELDS = ["dmg", "kb", "spd", "size", "shtspd", "mcst", "crt", "tagdmg", "arpen"]
MULT_DEFAULTS = {"dmg": "1f", "kb": "1f", "spd": "1f", "size": "1f", "shtspd": "1f", "mcst": "1f", "crt": "0",
                 "tagdmg": "0", "arpen": "0"}


def load_prefix_multipliers(lines):
    """Item.TryGetPrefixStatMultipliersForItem: the rows of its switch (defaults, then the case's assignments)."""
    head = next(i for i, l in enumerate(lines) if "public bool TryGetPrefixStatMultipliersForItem(" in l)
    sw = next(i for i in range(head, head + 20) if lines[i].strip() == "switch (rolledPrefix)")
    open_brace = sw + 1
    close = block_close(lines, open_brace)
    rows = {}
    labels = []
    body = []
    k = open_brace + 1
    pending_labels = []
    cur_body = None

    def finish(labs, stmts):
        row = dict(MULT_DEFAULTS)
        for st in stmts:
            m = re.match(r"^(\w+) = (-?\d+(?:\.\d+)?f?);$", st)
            if not m:
                raise SystemExit(f"unexpected prefix statement: {st}")
            if m.group(1) not in MULT_FIELDS:
                raise SystemExit(f"unexpected prefix field: {m.group(1)}")
            row[m.group(1)] = m.group(2)
        for lab in labs:
            rows[lab] = row

    stmts = []
    while k < close:
        st = lines[k].strip()
        m = re.match(r"^case (-?\d+):$", st)
        if m:
            if stmts or (pending_labels and cur_body is not None):
                finish(pending_labels, stmts)
                pending_labels = []
                stmts = []
            pending_labels.append(int(m.group(1)))
            cur_body = True
        elif st == "break;":
            finish(pending_labels, stmts)
            pending_labels = []
            stmts = []
            cur_body = None
        elif st in ("{", "}", ""):
            pass
        else:
            stmts.append(st)
        k += 1
    if pending_labels or stmts:
        raise SystemExit("prefix switch ends without break")
    return rows


def render_prefix_multipliers(rows):
    body = []
    body.append("/// One prefix's stat multipliers as `TryGetPrefixStatMultipliersForItem` leaves them after its switch.")
    body.append("#[derive(Clone, Copy, Debug, PartialEq)]")
    body.append("pub struct PrefixMult {")
    body.append("    pub dmg: f32,")
    body.append("    pub kb: f32,")
    body.append("    pub spd: f32,")
    body.append("    pub size: f32,")
    body.append("    pub shtspd: f32,")
    body.append("    pub mcst: f32,")
    body.append("    pub crt: i32,")
    body.append("    pub tagdmg: i32,")
    body.append("    pub arpen: i32,")
    body.append("}")
    body.append("")
    body.append("/// Rows for the prefixes whose switch case changes a multiplier, sorted by prefix id (defaults elsewhere).")
    body.append("pub static PREFIX_MULT_ROWS: &[(i32, PrefixMult)] = &[")
    for k in sorted(rows):
        r = rows[k]
        def f(x):
            v = x.rstrip("f")
            if "." not in v:
                v += ".0"
            return v + "f32"
        body.append(f"    ({k}, PrefixMult {{ dmg: {f(r['dmg'])}, kb: {f(r['kb'])}, spd: {f(r['spd'])}, size: {f(r['size'])}, "
                    f"shtspd: {f(r['shtspd'])}, mcst: {f(r['mcst'])}, crt: {r['crt']}, tagdmg: {r['tagdmg']}, arpen: {r['arpen']} }}),")
    body.append("];")
    return body


def render_prefix_table(sets, arrays, mult_rows=None):
    body = []
    body.append("//! GENERATED by tools/gen-item-defaults.py from pristine GameContent/Prefixes/PrefixLegacy.cs (plans/59 I36-005).")
    body.append("//! Do not edit.")
    body.append("")
    body.append("#![allow(clippy::all)]")
    body.append("")
    body.append("use crate::item::id_sets::IdSet;")
    body.append("")
    body.append("/// `PrefixLegacy.ItemSets` bool sets (membership of an item type in a prefix group).")
    for name in sorted(sets):
        kind, default, entries = sets[name]
        ents = ", ".join(f"({k}, {v})" for k, v in entries)
        const = ("PREFIX_ID_SET_" + rust_set_name(name[3:])) if name.startswith("ID_") else ("PREFIX_SET_" + rust_set_name(name))
        body.append(f"pub static {const}: IdSet = IdSet {{ default: {default}, entries: &[{ents}] }};")
    body.append("")
    body.append("/// `PrefixLegacy.Prefixes` lists: the prefixes an item of each group can roll, in pristine order.")
    for name in sorted(arrays):
        vals = ", ".join(str(v) for v in arrays[name])
        body.append(f"pub static {rust_set_name(name)}: &[i32] = &[{vals}];")
    if mult_rows is not None:
        body.append("")
        body.extend(render_prefix_multipliers(mult_rows))
    return "\n".join(body) + "\n"


def load_variant_types():
    """Item ids that `ItemVariants` registers (AddVariant in its static constructor): the only ones that can have a
    variant, since SelectVariant returns null for any other id."""
    text = open(os.path.join(PRISTINE, "GameContent", "Items", "ItemVariants.cs"), encoding="utf-8").read()
    ids = sorted({int(m) for m in re.findall(r"AddVariant\((\d+),", text)})
    return ids


VARIANT_IDS = {}
CONDITION_IDS = {}


def load_variants():
    """D8: `ItemVariant` and `ItemVariantCondition` names in declaration order (id = index + 1, 0 is no variant), and the
    `AddVariant(type, variant, conditions...)` rows of the static constructor, grouped per type as `SelectVariant` reads
    them (one entry per variant, its conditions in call order)."""
    text = open(os.path.join(PRISTINE, "GameContent", "Items", "ItemVariants.cs"), encoding="utf-8").read()
    names = re.findall(r"public static ItemVariant (\w+);", text)
    conds = re.findall(r"public static ItemVariantCondition (\w+);", text)
    ids = {name: i + 1 for i, name in enumerate(names)}
    cids = {name: i + 1 for i, name in enumerate(conds)}
    for name in conds:
        if not re.search(r"\b%s = new ItemVariantCondition\(" % name, text):
            raise SystemExit("condition " + name + " is not constructed in ItemVariants.cs")
    rows = {}
    order = []
    for m in re.finditer(r"AddVariant\((\d+), (\w+)((?:, \w+)*)\);", text):
        t = int(m.group(1))
        variant = m.group(2)
        if variant not in ids:
            raise SystemExit("AddVariant with an unknown variant " + variant)
        conditions = [c.strip(", ") for c in m.group(3).split(", ") if c.strip(", ")]
        for c in conditions:
            if c not in cids:
                raise SystemExit("AddVariant with an unknown condition " + c)
        if t not in rows:
            rows[t] = []
            order.append(t)
        entry = next((e for e in rows[t] if e[0] == variant), None)
        if entry is None:
            entry = (variant, [])
            rows[t].append(entry)
        entry[1].extend(conditions)
    return ids, cids, [(t, [(ids[v], [cids[c] for c in cs]) for v, cs in rows[t]]) for t in order]


def render_variant_table(ids, cids, rows):
    body = []
    body.append("//! GENERATED by tools/gen-item-defaults.py from pristine GameContent/Items/ItemVariants.cs (plans/59 D8, step 1).")
    body.append("//! Do not edit.")
    body.append("//!")
    body.append("//! `VARIANTS` is the `AddVariant` table: per item type, its variants in registration order, each with its")
    body.append("//! condition ids (`SelectVariant` takes the first variant with a condition met). The variant id is the ItemVariant's")
    body.append("//! index in pristine's declaration order, plus one; 0 is no variant. Read by `item::variants`.")
    body.append("")
    body.append("#![allow(clippy::all)]")
    body.append("")
    for name, i in ids.items():
        body.append(f"pub const VARIANT_{name_snake(name)}: u8 = {i};")
    for name, i in cids.items():
        body.append(f"pub const CONDITION_{name_snake(name)}: u8 = {i};")
    body.append("")
    body.append("/// (item type, [(variant id, [condition ids])]) in `AddVariant` order.")
    body.append("pub static VARIANTS: &[(i32, &[(u8, &[u8])])] = &[")
    for t, vs in rows:
        inner = ", ".join("(%d, &[%s])" % (v, ", ".join(str(c) for c in cs)) for v, cs in vs)
        body.append(f"    ({t}, &[{inner}]),")
    body.append("];")
    return "\n".join(body) + "\n"


def name_snake(name):
    """`StrongerVariant` -> `STRONGER`, `DisabledBossSummonVariant` -> `DISABLED_BOSS_SUMMON`, `RemixWorld` -> `REMIX_WORLD`."""
    base = re.sub(r"(Variant|World)$", "", name) if name.endswith("Variant") else name
    return re.sub(r"(?<!^)(?=[A-Z])", "_", base).upper()


def find_method(lines, name):
    """Body (start, end) of the single `name(int type)` overload."""
    for ov in load_item_methods(lines).get(name, []):
        if [p[1] for p in ov["params"]] == ["type"]:
            return ov["body"]
    raise SystemExit(f"method {name} not found")


# ---------------------------------------------------------------- expressions

TOKEN = re.compile(r"\s*(\d+\.\d+f?|\d+f|\d+|[A-Za-z_]\w*|==|!=|<=|>=|&&|\|\||\+\+|--|\+=|-=|\*=|/=|[-+*/%<>!()\[\],.:?={}])")


def tokenize(text):
    pos = 0
    toks = []
    text = text.rstrip()
    while pos < len(text):
        m = TOKEN.match(text, pos)
        if not m:
            raise Unsupported("token")
        toks.append(m.group(1))
        pos = m.end()
    return toks


class ExprParser:
    """Pratt-free recursive descent over C# expression tokens. Produces an AST of tuples."""

    BIN = [("||",), ("&&",), ("==", "!="), ("<", ">", "<=", ">="), ("+", "-"), ("*", "/", "%")]

    def __init__(self, toks):
        self.t = toks
        self.i = 0

    def peek(self):
        return self.t[self.i] if self.i < len(self.t) else None

    def take(self, want=None):
        tok = self.peek()
        if tok is None or (want is not None and tok != want):
            raise Unsupported("expected " + str(want))
        self.i += 1
        return tok

    def ternary(self):
        c = self.binary(0)
        if self.peek() == "?":
            self.take("?")
            a = self.ternary()
            self.take(":")
            b = self.ternary()
            return ("cond", c, a, b)
        return c

    def parse(self):
        e = self.ternary()
        if self.peek() is not None:
            raise Unsupported("trailing")
        return e

    def binary(self, level):
        if level == len(self.BIN):
            return self.unary()
        left = self.binary(level + 1)
        while self.peek() in self.BIN[level]:
            op = self.take()
            right = self.binary(level + 1)
            left = ("bin", op, left, right)
        return left

    def unary(self):
        tok = self.peek()
        if tok == "-":
            self.take()
            return ("un", "neg", self.unary())
        if tok == "!":
            self.take()
            return ("un", "not", self.unary())
        if tok == "(" and self.i + 2 < len(self.t) and self.t[self.i + 1] in CAST_TYPES and self.t[self.i + 2] == ")":
            self.take("(")
            ty = self.take()
            self.take(")")
            return ("cast", ty, self.unary())
        return self.primary()

    def primary(self):
        tok = self.take()
        if tok == "(":
            e = self.ternary()
            self.take(")")
            if self.peek() == "." and self.i + 1 < len(self.t) and self.t[self.i + 1] == "ToInt":
                self.take(".")
                self.take("ToInt")
                self.take("(")
                self.take(")")
                return ("cast", "int", e)
            return e
        if re.match(r"^\d", tok):
            if tok.endswith("f"):
                return ("float", float(tok[:-1]))
            if "." in tok:
                return ("double", float(tok))
            return ("int", int(tok))
        if tok in ("true", "false"):
            return ("bool", tok == "true")
        if tok == "null":
            return ("null",)
        if re.match(r"^[A-Za-z_]", tok):
            name = tok
            while self.peek() == ".":
                self.take(".")
                name = name + "." + self.take()
            if self.peek() == "[":
                self.take("[")
                idx = self.binary(0)
                self.take("]")
                return ("index", name, idx)
            if self.peek() == "(":
                self.take("(")
                args = []
                named = []
                if self.peek() != ")":
                    while True:
                        if self.i + 1 < len(self.t) and self.t[self.i + 1] == ":" and self.peek() not in ("?",):
                            pname = self.take()
                            self.take(":")
                            named.append((pname, self.ternary()))
                        else:
                            if named:
                                raise Unsupported("positional after named")
                            args.append(self.ternary())
                        if self.peek() == ",":
                            self.take(",")
                            continue
                        break
                self.take(")")
                return ("call", name, args, named)
            return ("id", name)
        raise Unsupported("primary " + tok)


def parse_expr(text):
    return ExprParser(tokenize(text)).parse()


# ---------------------------------------------------------------- generator

class Gen:
    def __init__(self, lines, fields, order, consts, sounds, methods, alias_text, sets):
        self.top = False
        self.slots = 0
        self.sets = sets
        self.lines = lines
        self.fields = fields
        self.order = order
        self.index = {rs: i for i, rs in enumerate(order)}
        self.consts = consts
        self.sounds = sounds
        self.methods = methods
        self.alias_text = alias_text
        self.raw = []
        self.depth = 0
        self.stats = {"set": 0, "raw": 0, "switch": 0, "if": 0, "inlined": 0, "return": 0, "sound": 0}

    # --- expression lowering: AST + env -> Expr tuple (raises Unsupported)
    def lower(self, ast, env):
        k = ast[0]
        if k == "double":
            return ("D", ast[1])
        if k == "int":
            return ("I", ast[1])
        if k == "float":
            return ("F", ast[1])
        if k == "bool":
            return ("B", ast[1])
        if k == "index":
            name, idx = ast[1], ast[2]
            if name == "Main.projHook":
                return ("ProjHook", self.lower(idx, env))
            if name == "ItemID.Sets.IsAMaterial":
                # Written at run time by Recipe.UpdateWhichItemsAreMaterials (not a literal set): an env input.
                return ("IsAMaterial", self.lower(idx, env))
            if name.startswith("ItemID.Sets.") and name[len("ItemID.Sets."):] in self.sets:
                kind, rust = self.sets[name[len("ItemID.Sets."):]]
                return ("SetBool" if kind == "bool" else "SetInt", rust, self.lower(idx, env))
            raise Unsupported("index " + name)
        if k == "id":
            name = ast[1]
            if name in env:
                bound = env[name]
                if bound[0] == "LocalVar":
                    return ("Local", bound[1])
                return bound
            if name == "Main.infectedSeed":
                # A world flag (the registry's seed): an input of the defaults run (DefaultsEnv::infected_seed).
                return ("InfectedSeed",)
            if name == "type":
                if self.top:
                    return ("Field", self.index[self.fields["type"][0]])
                return ("Type",)
            if name == "ItemID.Count":
                return ("Count",)
            if name == "CommonMaxStack":
                return ("I", COMMON_MAX_STACK)
            if name in self.fields and name not in ("type",):
                rs, rt, ct = self.fields[name]
                return ("Field", self.index[rs])
            if name in self.consts:
                return ("I", self.consts[name]) if "." in name else ("I", self.consts[name])
            if name in self.alias_text:
                return self.lower(parse_expr(self.alias_text[name]), {})
            raise Unsupported("id " + name)
        if k == "bin":
            op = ast[1]
            sides = (ast[2], ast[3])
            if op in ("==", "!=") and any(x == ("id", "Variant") for x in sides):
                other = sides[1] if sides[0] == ("id", "Variant") else sides[0]
                if other[0] == "id" and other[1].startswith("ItemVariants."):
                    name = other[1][len("ItemVariants."):]
                    if name not in VARIANT_IDS:
                        raise Unsupported("variant name " + name)
                    v = ("VariantIs", VARIANT_IDS[name])
                    return v if op == "==" else ("Un", "not", v)
                raise Unsupported("variant compare")
            a = self.lower(ast[2], env)
            b = self.lower(ast[3], env)
            return ("Bin", op, a, b)
        if k == "un":
            return ("Un", ast[1], self.lower(ast[2], env))
        if k == "cond":
            return ("Cond", self.lower(ast[1], env), self.lower(ast[2], env), self.lower(ast[3], env))
        if k == "cast":
            if ast[1] not in CAST_TYPES:
                raise Unsupported("cast")
            return ("Cast", ast[1], self.lower(ast[2], env))
        if k == "call":
            name, args, named = ast[1], ast[2], ast[3]
            if name in ("GameShaders.Armor.GetShaderIdFromItemId", "GameShaders.Hair.GetShaderIdFromItemId"):
                if len(args) != 1 or named:
                    raise Unsupported("dye arity")
                kind = "DyeArmor" if "Armor" in name else "DyeHair"
                return (kind, self.lower(args[0], env))
            if name in CALL_FNS:
                if named:
                    raise Unsupported("named")
                if len(args) > 4:
                    raise Unsupported("arity")
                lowered = [self.lower(a, env) for a in args]
                while len(lowered) < 4:
                    lowered.append(("I", 0))
                return ("Call", CALL_FNS[name], lowered)
            raise Unsupported("call " + name)
        raise Unsupported("expr " + k)

    def member_const(self, ast, env):
        """A `Class.Name` constant as Expr, or None."""
        return None

    # --- statements
    def text_of(self, i, j):
        return " ".join(l.strip() for l in self.lines[i:j + 1])

    def raw_op(self, text):
        self.raw.append(" ".join(text.split()))
        self.stats["raw"] += 1
        return ("Raw", len(self.raw) - 1)

    def statements(self, i, end, env):
        ops = []
        while i < end:
            got, i = self.statement(i, end, env)
            ops.extend(got)
        return ops

    def simple_span(self, i, end):
        j = i
        text = self.lines[i].strip()
        while not text.endswith(";") and j + 1 < end:
            j += 1
            text += " " + self.lines[j].strip()
        return text, j

    def statement(self, i, end, env):
        s = self.lines[i].strip()
        if s == "":
            return [], i + 1
        if s == "break;":
            # Ends the enclosing switch (a `break` inside an `if` of a case body stops the rest of the body too).
            return [("Break",)], i + 1
        m = re.match(r"^goto case (-?\d+);$", s)
        if m:
            return [("Goto", int(m.group(1)))], i + 1
        if s == "return;":
            if self.depth > 0:
                return [self.raw_op(s)], i + 1
            self.stats["return"] += 1
            return [("Return",)], i + 1
        if s.startswith("switch (type)"):
            return self.switch(i, end, env)
        if s.startswith("if ("):
            return self.if_chain(i, end, env)
        if s == "{":
            close = block_close(self.lines, i)
            return self.statements(i + 1, close, env), close + 1
        if re.match(r"^(for|foreach|while|do|using|lock|try|switch|else)\b", s):
            close = block_close(self.lines, i)
            return [self.raw_op(self.text_of(i, close))], close + 1
        text, j = self.simple_span(i, end)
        try:
            return self.simple(text, env), j + 1
        except Unsupported:
            return [self.raw_op(text)], j + 1

    def simple(self, text, env):
        """One statement that ends in ';' on one line (after joining). Returns ops or raises Unsupported."""
        t = text.rstrip(";").strip()
        if re.search(r"\bvariant\b", t):
            # `Variant = variant;` and the ItemVariants.SelectVariant prelude: the variant is world-dependent (D8)
            return [("Variant",)]
        if t == "RebuildTooltip()":
            return [("Presentation", "RebuildTooltip")]
        m = re.match(r"^(int|float|double|bool) (\w+) = (.+)$", t)
        if m:
            ty, name = m.group(1), m.group(2)
            value = self.lower(parse_expr(m.group(3)), env)
            slot = self.slots
            self.slots += 1
            env[name] = ("LocalVar", slot, ty)
            self.stats["set"] += 1
            return [("SetLocal", slot, ty, value)]
        m = re.match(r"^(\w+)\s*(\+=|-=|\*=|/=|=)\s*(.+)$", t)
        if m and m.group(1) in env and env[m.group(1)][0] == "LocalVar":
            _, slot, ty = env[m.group(1)]
            value = self.lower(parse_expr(m.group(3)), env)
            if m.group(2) != "=":
                value = ("Bin", m.group(2)[0], ("Local", slot), value)
            self.stats["set"] += 1
            return [("SetLocal", slot, ty, value)]
        m = re.match(r"^UseSound = (SoundID\.\w+|null)$", t)
        if m:
            self.stats["sound"] += 1
            if m.group(1) == "null":
                return [("SoundNone",)]
            if m.group(1) not in self.sounds:
                raise Unsupported("sound")
            return [("Sound", m.group(1))]
        m = re.match(r"^(\w+) = \((\w+) = (.+)\)$", t)
        if m and m.group(2) in self.fields and m.group(1) in self.fields:
            inner = self.simple(f"{m.group(2)} = {m.group(3)};", env)
            rs_inner = self.index[self.fields[m.group(2)][0]]
            rs_outer = self.index[self.fields[m.group(1)][0]]
            self.stats["set"] += 1
            return inner + [("Set", rs_outer, ("Field", rs_inner))]
        m = re.match(r"^color = new Color\((\d+), (\d+), (\d+), (\d+)\)$", t)
        if m and "color" not in self.fields and "color" not in env:
            # The draw colour is not in the record; it is a native output (ColorValue), set by the caller after the record.
            return [("SetColor", tuple(int(g) for g in m.groups()))]
        m = re.match(r"^color = Main\.player\[Main\.myPlayer\]\.(hairColor|pantsColor|shirtColor|skinColor)$", t)
        if m and "color" not in self.fields and "color" not in env:
            # A colour of the local player: the caller reads it (an unpacked managed read, a named input of the run).
            return [("ColorSource", m.group(1))]
        m = re.match(r"^(\w+) = (null|default)$", t)
        if m and m.group(1) not in self.fields and m.group(1) not in env:
            # a reference, nullable or presentation field the record does not hold (BestiaryNotes, shopCustomPrice,
            # color): a reset to its default has no effect on the record
            return [("ClearRef", m.group(1))]
        m = re.match(r"^(this\.)?(\w+)\s*(\+=|-=|\*=|/=|=)\s*(.+)$", t)
        if m and not t.endswith("++"):
            target = m.group(2)
            if m.group(1) is None and target in env:
                raise Unsupported("local assignment")
            if target == "type" and m.group(1):
                target_field = "type"
            else:
                target_field = target
            if target_field not in self.fields:
                raise Unsupported("target " + target_field)
            rs = self.fields[target_field][0]
            value = self.lower(parse_expr(m.group(4)), env)
            if m.group(3) != "=":
                op = m.group(3)[0]
                value = ("Bin", op, ("Field", self.index[rs]), value)
            self.stats["set"] += 1
            return [("Set", self.index[rs], value)]
        m = re.match(r"^(\w+)(\+\+|--)$", t)
        if m:
            name = m.group(1)
            if name not in self.fields:
                raise Unsupported("target")
            rs = self.fields[name][0]
            op = "+" if m.group(2) == "++" else "-"
            self.stats["set"] += 1
            return [("Set", self.index[rs], ("Bin", op, ("Field", self.index[rs]), ("I", 1)))]
        m = re.match(r"^(\w+)\((.*)\)$", t)
        if m:
            return self.call_statement(m.group(1), t, env)
        raise Unsupported("statement")

    def call_statement(self, name, text, env):
        ast = parse_expr(text)
        if ast[0] != "call":
            raise Unsupported("call")
        _, _, args, named = ast
        if self.depth >= INLINE_DEPTH_MAX:
            raise Unsupported("depth")
        overloads = self.methods.get(name)
        if not overloads:
            raise Unsupported("no method " + name)
        if name in SET_METHODS:
            if len(args) == 1 and not named:
                return [("SubCall", SET_METHODS.index(name), self.lower(args[0], env))]
            raise Unsupported("SetDefaultsN arity")
        if name == "SetDefaults":
            if len(args) == 1 and not named:
                return [("Recurse", self.lower(args[0], env))]
            raise Unsupported("SetDefaults arity")
        ov = self.choose(overloads, args, named)
        bound = {}
        params = ov["params"]
        values = [None] * len(params)
        for k, a in enumerate(args):
            values[k] = a
        for pname, a in named:
            idx = [p[1] for p in params].index(pname)
            values[idx] = a
        for k, (ty, pname, default) in enumerate(params):
            if values[k] is None:
                if default is None:
                    raise Unsupported("missing argument")
                values[k] = parse_expr(default)
            lowered = self.lower(values[k], env)
            if ty in CAST_TYPES and ty != "double":
                lowered = ("Cast", ty, lowered)
            bound[pname] = lowered
        self.stats["inlined"] += 1
        self.depth += 1
        try:
            start, close = ov["body"]
            ops = self.statements(start, close, bound)
        finally:
            self.depth -= 1
        return ops

    def choose(self, overloads, args, named):
        n = len(args) + len(named)
        cands = []
        for ov in overloads:
            params = ov["params"]
            required = sum(1 for p in params if p[2] is None)
            if required <= n <= len(params):
                cands.append(ov)
        if not cands:
            raise Unsupported("arity")
        if len(cands) == 1:
            return cands[0]
        first = args[0] if args else None
        if first is not None and first[0] == "cast":
            for ov in cands:
                if ov["params"] and ov["params"][0][0] == first[1]:
                    return ov
        for ov in cands:
            if ov["params"] and ov["params"][0][0] == "int":
                return ov
        raise Unsupported("overload")

    def switch(self, i, end, env):
        b = i + 1
        while self.lines[b].strip() != "{":
            b += 1
        close = block_close(self.lines, b)
        # The labels sit at the depth of the `switch` line (C# style), at any nesting: a nested switch is at 3 tabs, and
        # matching the depth of the top-level ones dropped nested switches silently. No label is an error.
        depth = len(self.lines[i]) - len(self.lines[i].lstrip("\t"))
        label = re.compile(r"^\t{%d}(case (-?\d+)|default):$" % depth)
        positions = []
        for k in range(b + 1, close):
            m = label.match(self.lines[k])
            if m:
                positions.append((k, int(m.group(2)) if m.group(2) else "default"))
        if not positions:
            raise Unsupported("switch without labels at line %d" % (i + 1))
        cases, default, pending = [], [], []
        for idx, (k, lab) in enumerate(positions):
            nxt = positions[idx + 1][0] if idx + 1 < len(positions) else close
            body = self.statements(k + 1, nxt, env)
            has_body = any(self.lines[x].strip() for x in range(k + 1, nxt))
            if not has_body and idx + 1 < len(positions):
                pending.append(lab)
                continue
            for l in pending + [lab]:
                if l == "default":
                    default = body
                else:
                    cases.append((l, body))
            pending = []
        self.stats["switch"] += 1
        return [("Switch", cases, default)], close + 1

    def if_chain(self, i, end, env):
        head = re.sub(r"^else ", "", self.lines[i].strip())
        close = block_close(self.lines, i)
        if re.search(r"\bvariant\b", head):
            k = close
            while k + 1 < end and self.lines[k + 1].strip().startswith("else"):
                k = block_close(self.lines, k + 1) if self.lines[k + 1].strip() != "else" else block_close(self.lines, k + 2)
            return [("Variant",)], k + 1
        m = re.match(r"^if \((.*)\)\s*\{?$", head)
        cond = None
        if m:
            try:
                cond = self.lower(parse_expr(m.group(1)), env)
            except Unsupported:
                cond = None
        if cond is None:
            k = close
            while k + 1 < end and self.lines[k + 1].strip().startswith("else"):
                k = block_close(self.lines, k + 1) if self.lines[k + 1].strip() != "else" else block_close(self.lines, k + 2)
            return [self.raw_op(self.text_of(i, k))], k + 1
        then_ops = self.statements(i + 2, close, env)
        self.stats["if"] += 1
        k = close
        if k + 1 < end and self.lines[k + 1].strip().startswith("else"):
            head2 = self.lines[k + 1].strip()
            if head2.startswith("else if"):
                nested, nk = self.if_chain(k + 1, end, env)
                return [("If", cond, then_ops, nested)], nk
            open_line = k + 2 if head2 == "else" else k + 1
            close2 = block_close(self.lines, open_line)
            else_ops = self.statements(open_line + 1, close2, env)
            return [("If", cond, then_ops, else_ops)], close2 + 1
        return [("If", cond, then_ops, [])], k + 1


# ---------------------------------------------------------------- rendering

BIN_RUST = {"+": "Add", "-": "Sub", "*": "Mul", "/": "Div", "%": "Rem", "==": "Eq", "!=": "Ne", "<": "Lt",
            ">": "Gt", "<=": "Le", ">=": "Ge", "&&": "And", "||": "Or"}
CAST_RUST = {"ushort": "Ushort", "sbyte": "Sbyte", "byte": "Byte", "short": "Short", "int": "Int", "float": "Float",
             "double": "Double", "long": "Long", "uint": "Uint", "ulong": "Ulong"}


# `Main.player[Main.myPlayer].<name>` colours of the local player (the caller reads them; ColorSource in the table).
COLOR_SOURCES = {"hairColor": "Hair", "pantsColor": "Pants", "shirtColor": "Shirt", "skinColor": "Skin"}


def rust_expr(e):
    k = e[0]
    if k == "I":
        return f"Expr::I({e[1]})"
    if k == "F":
        return f"Expr::F({repr(float(e[1]))}f32)"
    if k == "B":
        return f"Expr::B({'true' if e[1] else 'false'})"
    if k == "Type":
        return "Expr::Type"
    if k == "Field":
        return f"Expr::Field({e[1]})"
    if k == "Bin":
        return f"Expr::Bin(BinOp::{BIN_RUST[e[1]]}, &{rust_expr(e[2])}, &{rust_expr(e[3])})"
    if k == "Un":
        return f"Expr::Un(UnOp::{'Neg' if e[1] == 'neg' else 'Not'}, &{rust_expr(e[2])})"
    if k == "Cast":
        return f"Expr::Cast(CastTy::{CAST_RUST[e[1]]}, &{rust_expr(e[2])})"
    if k == "Call":
        args = ", ".join(rust_expr(a) for a in e[2])
        return f"Expr::Call(CallFn::{e[1]}, &[{args}])"
    if k == "D":
        return f"Expr::D({repr(float(e[1]))})"
    if k == "Count":
        return "Expr::Count"
    if k == "Local":
        return f"Expr::Local({e[1]})"
    if k == "Cond":
        return f"Expr::Cond(&{rust_expr(e[1])}, &{rust_expr(e[2])}, &{rust_expr(e[3])})"
    if k == "ProjHook":
        return f"Expr::ProjHook(&{rust_expr(e[1])})"
    if k == "DyeArmor":
        return f"Expr::DyeArmor(&{rust_expr(e[1])})"
    if k == "DyeHair":
        return f"Expr::DyeHair(&{rust_expr(e[1])})"
    if k in ("SetBool", "SetInt"):
        return f"Expr::{k}(&crate::item::id_sets::{e[1]}, &{rust_expr(e[2])})"
    if k == "VariantIs":
        return f"Expr::VariantIs({e[1]})"
    if k == "InfectedSeed":
        return "Expr::InfectedSeed"
    if k == "IsAMaterial":
        return f"Expr::IsAMaterial(&{rust_expr(e[1])})"
    raise SystemExit("unknown expr " + k)


def render_ops(ops, indent):
    pad = "    " * indent
    out = []
    for op in ops:
        kind = op[0]
        if kind == "Set":
            out.append(f"{pad}DefaultOp::Set {{ field: {op[1]}, expr: &{rust_expr(op[2])} }},")
        elif kind == "Sound":
            out.append(f"{pad}DefaultOp::Sound {{ name: \"{op[1]}\" }},")
        elif kind == "SoundNone":
            out.append(f"{pad}DefaultOp::SoundNone,")
        elif kind == "Raw":
            out.append(f"{pad}DefaultOp::Raw({op[1]}),")
        elif kind == "Goto":
            out.append(f"{pad}DefaultOp::Goto({op[1]}),")
        elif kind == "SetLocal":
            out.append(f"{pad}DefaultOp::SetLocal {{ slot: {op[1]}, ty: CastTy::{CAST_RUST[op[2]]}, expr: &{rust_expr(op[3])} }},")
        elif kind == "SubCall":
            out.append(f"{pad}DefaultOp::SubCall {{ method: {op[1]}, arg: &{rust_expr(op[2])} }},")
        elif kind == "Recurse":
            out.append(f"{pad}DefaultOp::Recurse(&{rust_expr(op[1])}),")
        elif kind == "Variant":
            out.append(f"{pad}DefaultOp::Variant,")
        elif kind == "ClearRef":
            out.append(f"{pad}DefaultOp::ClearRef(\"{op[1]}\"),")
        elif kind == "Presentation":
            out.append(f"{pad}DefaultOp::Presentation(\"{op[1]}\"),")
        elif kind == "SetColor":
            out.append(f"{pad}DefaultOp::SetColor {{ r: {op[1][0]}, g: {op[1][1]}, b: {op[1][2]}, a: {op[1][3]} }},")
        elif kind == "ColorSource":
            out.append(f"{pad}DefaultOp::ColorSource(ColorSource::{COLOR_SOURCES[op[1]]}),")
        elif kind == "Return":
            out.append(f"{pad}DefaultOp::Return,")
        elif kind == "Break":
            out.append(f"{pad}DefaultOp::Break,")
        elif kind == "Switch":
            out.append(f"{pad}DefaultOp::Switch {{")
            out.append(f"{pad}    cases: &[")
            for lab, body in op[1]:
                out.append(f"{pad}        ({lab}, &[")
                out.extend(render_ops(body, indent + 3))
                out.append(f"{pad}        ]),")
            out.append(f"{pad}    ],")
            out.append(f"{pad}    default: &[")
            out.extend(render_ops(op[2], indent + 2))
            out.append(f"{pad}    ],")
            out.append(f"{pad}}},")
        elif kind == "If":
            out.append(f"{pad}DefaultOp::If {{")
            out.append(f"{pad}    cond: &{rust_expr(op[1])},")
            out.append(f"{pad}    then: &[")
            out.extend(render_ops(op[2], indent + 2))
            out.append(f"{pad}    ],")
            out.append(f"{pad}    otherwise: &[")
            out.extend(render_ops(op[3], indent + 2))
            out.append(f"{pad}    ],")
            out.append(f"{pad}}},")
    return out


def render_table(rust_order, fields_by_rs, raw, all_ops, top_ops):
    body = []
    body.append("//! GENERATED by tools/gen-item-defaults.py from pristine Item.cs (plans/59 D3, I36-001, step 2b). Do not edit.")
    body.append("//!")
    body.append("//! `ITEM_DEFAULT_OPS[i]` is the op list of the i-th `SetDefaultsN` method. The interpreter is `item::defaults`.")
    body.append("")
    body.append("#![allow(clippy::all)]")
    body.append("")
    body.append("use super::defaults::{BinOp, CallFn, CastTy, ColorSource, DefaultOp, Expr, UnOp, Val};")
    body.append("use crate::item_record::ItemRecord;")
    body.append("")
    body.append("pub const SET_DEFAULTS_METHODS: usize = %d;" % len(SET_METHODS))
    body.append("/// The number of local-variable slots the op trees use (declarations of inlined helper bodies).")
    body.append("pub const LOCAL_SLOTS: usize = %d;" % LOCAL_SLOTS[0])
    body.append("")
    body.append("pub static RAW_TEXT: &[&str] = &[")
    for t in raw:
        body.append("    " + repr(t).replace("'", '"') + ",")
    body.append("];")
    body.append("")
    body.append("/// The top-level `SetDefaults(int Type, ItemVariant variant)` body: `ResetStats`, the id-range dispatch (SubCall),")
    body.append("/// the post-steps. Run for `SetDefaults(type)`.")
    body.append("pub static ITEM_DEFAULTS_TOP: &[DefaultOp] = &[")
    body.extend(render_ops(top_ops, 2))
    body.append("];")
    body.append("")
    body.append("pub static ITEM_DEFAULT_OPS: &[&[DefaultOp]] = &[")
    for name, ops in all_ops:
        body.append(f"    // {name}")
        body.append("    &[")
        body.extend(render_ops(ops, 2))
        body.append("    ],")
    body.append("];")
    body.append("")
    body.append("/// Reads one record field as a value (the `Expr::Field` operand).")
    body.append("pub fn read_item_field(rec: &ItemRecord, field: u8) -> Val {")
    body.append("    match field {")
    for idx, rs in enumerate(rust_order):
        rtype = fields_by_rs[rs][1]
        ctype = fields_by_rs[rs][2]
        if ctype == "bool":
            val = f"Val::B(rec.{rs} != 0)"
        elif rtype == "f32":
            val = f"Val::F(rec.{rs})"
        else:
            val = f"Val::I(rec.{rs} as i32)"
        body.append(f"        {idx} => {val},")
    body.append("        _ => Val::I(0),")
    body.append("    }")
    body.append("}")
    body.append("")
    body.append("/// Writes one record field from a value (the `Set` op), converting as the C# assignment does.")
    body.append("pub fn set_item_field(rec: &mut ItemRecord, field: u8, val: Val) {")
    body.append("    match field {")
    for idx, rs in enumerate(rust_order):
        rtype = fields_by_rs[rs][1]
        ctype = fields_by_rs[rs][2]
        if ctype == "bool":
            val_code = "val.as_bool() as u8"
        elif rtype == "f32":
            val_code = "val.as_f32()"
        else:
            val_code = f"val.as_i32() as {rtype}"
        body.append(f"        {idx} => rec.{rs} = {val_code},")
    body.append("        _ => {}")
    body.append("    }")
    body.append("}")
    return "\n".join(body) + "\n"


def rust_set_name(name):
    return re.sub(r"(?<!^)(?=[A-Z])", "_", name).upper()


def render_id_sets(sets, variant_ids, overrides):
    body = []
    body.append("//! GENERATED by tools/gen-item-defaults.py from pristine ID/ItemID.cs (`ItemID.Sets` bool and int sets) and")
    body.append("//! GameContent/Items/ItemVariants.cs (`AddVariant` ids). Do not edit (plans/59 step 2b).")
    body.append("//!")
    body.append("//! A set is a default and the entries that differ from it, sorted by id. Lookups are binary searches, so no")
    body.append("//! set is sized by the content count (plans/59 rule 1). Bool sets store 1 or 0.")
    body.append("")
    body.append("#![allow(clippy::all)]")
    body.append("")
    body.append("/// One `ItemID.Sets` table.")
    body.append("#[derive(Clone, Copy, Debug, PartialEq)]")
    body.append("pub struct IdSet {")
    body.append("    pub default: i32,")
    body.append("    pub entries: &'static [(i32, i32)],")
    body.append("}")
    body.append("")
    body.append("impl IdSet {")
    body.append("    /// The value for `id` (the default when no entry names it).")
    body.append("    pub fn get(&self, id: i32) -> i32 {")
    body.append("        match self.entries.binary_search_by_key(&id, |e| e.0) {")
    body.append("            Ok(k) => self.entries[k].1,")
    body.append("            Err(_) => self.default,")
    body.append("        }")
    body.append("    }")
    body.append("}")
    body.append("")
    for name in sorted(sets):
        kind, default, entries = sets[name]
        ents = ", ".join(f"({k}, {v})" for k, v in entries)
        body.append(f"/// `ItemID.Sets.{name}` ({kind} set).")
        body.append(f"pub static {rust_set_name(name)}: IdSet = IdSet {{ default: {default}, entries: &[{ents}] }};")
    body.append("")
    body.append("/// One `bool?` override table (`ItemID.Sets.*Override`): an entry is `Some(value)`, a missing id is `None`.")
    body.append("pub struct OverrideSet {")
    body.append("    pub entries: &'static [(i32, u8)],")
    body.append("}")
    body.append("")
    body.append("impl OverrideSet {")
    body.append("    /// `Set[id]` as a `bool?`: `Some(value)` when an entry names the id.")
    body.append("    pub fn get(&self, id: i32) -> Option<bool> {")
    body.append("        match self.entries.binary_search_by_key(&id, |e| e.0) {")
    body.append("            Ok(k) => Some(self.entries[k].1 != 0),")
    body.append("            Err(_) => None,")
    body.append("        }")
    body.append("    }")
    body.append("}")
    body.append("")
    for name in sorted(overrides):
        ents = ", ".join(f"({k}, {v})" for k, v in overrides[name])
        body.append(f"/// `ItemID.Sets.{name}` (bool? override).")
        body.append(f"pub static {rust_set_name(name)}: OverrideSet = OverrideSet {{ entries: &[{ents}] }};")
    body.append("")
    ents = ", ".join(f"({k}, 1)" for k in variant_ids)
    body.append("/// Item ids that `ItemVariants` registers (a variant can be selected only for these; the rest have none).")
    body.append(f"pub static VARIANT_TYPES: IdSet = IdSet {{ default: 0, entries: &[{ents}] }};")
    return "\n".join(body) + "\n"


def main():
    check = "--check" in sys.argv
    verbose = "-v" in sys.argv
    lines = open(ITEM_CS, encoding="utf-8").read().split("\n")
    fields, order = load_record_fields()
    consts, sounds, dups = load_constants()
    if dups:
        print(f"warning: {dups} duplicate constant names with different values", file=sys.stderr)
    id_sets, skipped_sets = load_id_sets(consts)
    variant_ids = load_variant_types()
    global VARIANT_IDS, CONDITION_IDS
    VARIANT_IDS, CONDITION_IDS, variant_rows = load_variants()
    methods = load_item_methods(lines)
    alias_pat = re.compile(r"^\t(?:private|public|internal) (?:static )?readonly int (\w+) = (.+);$")
    alias_text = {}
    for line in lines[:400]:
        m = alias_pat.match(line)
        if m:
            alias_text[m.group(1)] = m.group(2)
    set_names = {name: (kind, rust_set_name(name)) for name, (kind, _, _) in id_sets.items()}
    gen = Gen(lines, fields, order, consts, sounds, methods, alias_text, set_names)
    all_ops = []
    for name in SET_METHODS:
        s, e = find_method(lines, name)
        all_ops.append((name, gen.statements(s, e, {})))
    # SetDefaults(int Type, ItemVariant variant): the top-level list (ResetStats inlined, the dispatch, post-steps)
    top_overloads = [ov for ov in methods.get("SetDefaults", []) if [p[1] for p in ov["params"]][:1] == ["Type"]]
    if len(top_overloads) != 1:
        raise SystemExit("SetDefaults(int Type, ...) not found")
    if sum(1 for l in lines if re.search(r"\bCommonMaxStack\s*=[^=]", l)) != 1:
        raise SystemExit("CommonMaxStack is assigned somewhere else; it is no longer a literal")
    gen.top = True
    LOCAL_SLOTS[0] = 0
    top_start, top_end = top_overloads[0]["body"]
    top_ops = gen.statements(top_start, top_end, {"Type": ("Type",)})
    gen.top = False
    LOCAL_SLOTS[0] = gen.slots
    fields_by_rs = {rs: (cs, rt, ct) for cs, (rs, rt, ct) in fields.items()}
    # Self-test (plan 59, step 0): every `case N:` label value of the SetDefaults bodies (nested switches included) is a
    # case of the table, and the table has at least one entry per pristine label. A fall-through group copies its body
    # once per label, so the table can have more entries than pristine has labels; the value sets must be equal.
    pristine_values, pristine_labels = set(), 0
    for name in SET_METHODS:
        s0, e0 = find_method(lines, name)
        for l in lines[s0:e0]:
            m = re.match(r"\s*case (-?\d+):", l)
            if m:
                pristine_values.add(int(m.group(1)))
                pristine_labels += 1
    top_s, top_e = top_overloads[0]["body"]
    for l in lines[top_s:top_e]:
        m = re.match(r"\s*case (-?\d+):", l)
        if m:
            pristine_values.add(int(m.group(1)))
            pristine_labels += 1
    text = render_table(order, fields_by_rs, gen.raw, all_ops, top_ops)
    # The item count (ItemID.Count) as a generated constant: the registry's number, checked against the live registry by the
    # bridge on every call (`trs_item_set_defaults` returns ERR_ENV_RANGE on a mismatch).
    count_m = re.search(r"public static readonly short Count = (\d+);", "\n".join(open(os.path.join(PRISTINE, "ID", "ItemID.cs"), encoding="utf-8").read().split("\n")[:14000]))
    if not count_m:
        raise SystemExit("ItemID.Count not found in ID/ItemID.cs")
    text = text.rstrip("\n") + "\n\n/// The vanilla `ItemID.Count` (pristine ID/ItemID.cs): the native client's start value and the tests' (the running count is the registry's, item/registry.rs).\npub const VANILLA_ITEM_COUNT: i32 = %s;\n" % count_m.group(1)
    table_values = {int(v) for v in re.findall(r"^\s+\((-?\d+), &\[", text, re.M)}
    table_entries = len(re.findall(r"^\s+\((-?\d+), &\[", text, re.M))
    all_values = {int(m.group(1)) for l in lines for m in [re.match(r"\s*case (-?\d+):", l)] if m}
    # Every label of the SetDefaults scope is in the table; every table label is a case somewhere in Item.cs (the
    # helpers inlined into the table have switches of their own).
    if not (pristine_values <= table_values <= all_values) or table_entries < pristine_labels:
        raise SystemExit(f"item defaults: labels dropped or invented (scope {len(pristine_values)}, table {len(table_values)}, "
                         f"entries {table_entries} vs labels {pristine_labels})")
    print(f"case labels: {len(table_values)} values, {table_entries} entries, {pristine_labels} pristine labels")
    overrides = load_override_sets(consts)
    sets_text = render_id_sets(id_sets, variant_ids, overrides)
    prefix_sets, prefix_arrays, prefix_skipped = load_prefix_tables(consts)
    prefix_mult = load_prefix_multipliers(lines)
    prefix_text = render_prefix_table(prefix_sets, prefix_arrays, prefix_mult)
    variant_text = render_variant_table(VARIANT_IDS, CONDITION_IDS, variant_rows)
    st = gen.stats
    print(f"stats: set={st['set']} sound={st['sound']} inlined={st['inlined']} switch={st['switch']} "
          f"if={st['if']} return={st['return']} raw={st['raw']}")
    print(f"id sets: {len(id_sets)} emitted, skipped {len(skipped_sets)} {skipped_sets}; variant ids: {len(variant_ids)}; "
          f"bool? overrides: {len(overrides)}")
    if verbose:
        for t in gen.raw:
            print("RAW:", t[:160])
    if check:
        ok = True
        for path, want in ((OUT, text), (SETS_OUT, sets_text), (PREFIX_OUT, prefix_text), (VARIANT_OUT, variant_text)):
            current = open(path, encoding="utf-8").read() if os.path.exists(path) else ""
            if current != want:
                print(f"{path} would change", file=sys.stderr)
                ok = False
        if not ok:
            sys.exit(1)
        print("item defaults table and id sets are current")
        return
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    print(f"prefix tables: {len(prefix_sets)} sets (skipped {prefix_skipped}), {len(prefix_arrays)} arrays, "
          f"{len(prefix_mult)} multiplier rows")
    for path, want in ((OUT, text), (SETS_OUT, sets_text), (PREFIX_OUT, prefix_text), (VARIANT_OUT, variant_text)):
        with open(path, "w", encoding="utf-8") as f:
            f.write(want)
        print("wrote", path)


if __name__ == "__main__":
    main()
