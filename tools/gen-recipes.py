#!/usr/bin/env python3
"""Generate the recipe table (plans/59-item-module-roadmap.md, step 5, D4).

Pristine `Main.Initialize` calls `Recipe.SetupRecipeGroups()` and then `Recipe.SetupRecipes()`. The builder API of
`Recipe` is stateful: `currentRecipe` is a static object that the `currentRecipe.*` statements fill, and `AddRecipe()`
stores it in the next `Main.recipe` slot and replaces it with a fresh `Recipe`. This script simulates that builder over
the statements of pristine `Recipe.cs` (plain file reads: no game run, no oracle):

  SetupRecipeGroups          `RecipeGroups.X = new RecipeGroup(name, ids..).Register();` (registration index = RegisteredId)
  SetupRecipes               the seven id-range loops (`for (int i = A; i <= B; i++)`, one over a local `int[,]` with
                             `GetLength(0)`), `AddRecipe()` inside loop bodies, `Recipe x = currentRecipe;` aliases,
                             local `int[]` arrays with element stores, `if` blocks, and the furniture helpers
                             (`AddStandardFurnitureSetRecipes` and friends) and `AddCritterStatueRecipe`, inlined with
                             their parameters bound (defaults included)
  SetupTileInheritance       `AddTileCountsAs(tile, equivalent)` pairs, in order
  UpdateInheritedTilesUsedInRecipes   simulated in place (ascending tile order, as pristine)

Expressions reuse the parser and the C# int/float rules of tools/gen-item-defaults.py (loaded with importlib, so the two
generators cannot disagree on arithmetic). Any statement the simulator does not know is a generator ERROR: rows are either
exact or not generated, never a Raw row.

Post-processing that is not simulated here, because it reads item defaults (`createTile`, `createWall`) that only the Rust
interpreter computes, or writes derived sets: `CreateReverseWallRecipes`, `CreateReversePlatformRecipes` (the reverse
rows are added at run time by `item::recipe`, in the same order), `CreateRequiredItemQuickLookups`,
`UpdateWhichItemsAreMaterials`, `UpdateWhichItemsAreCrafted`, `UpdateMaterialFieldForAllRecipes` (Refresh only),
`value.SortDecraftingEntries()` (decraft ids need item value), `ShimmerTransforms.UpdateRecipeSets()`. They are listed in
the output header and are checked by name, so a new post-step in pristine is an error here.

Outputs (committed; the decompiled source is not):
  rust/crates/terraria_rs/src/item/recipe_table.rs   GENERATED: RECIPE_GROUPS, RECIPE_ROWS (AddRecipe order), the tile tables

Usage: tools/gen-recipes.py [--check] [-v]   (--check: exit 1 if the output would change; -v lists type-0 rows)
"""
import importlib.util
import os
import re
import struct
import sys

sys.dont_write_bytecode = True

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HERE = os.path.dirname(os.path.abspath(__file__))
_spec = importlib.util.spec_from_file_location("gen_item_defaults", os.path.join(HERE, "gen-item-defaults.py"))
gid = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(gid)

PRISTINE = gid.PRISTINE
RECIPE_CS = os.path.join(PRISTINE, "Recipe.cs")
TILE_CS = os.path.join(PRISTINE, "ID", "TileID.cs")
OUT = os.path.join(ROOT, "rust", "crates", "terraria_rs", "src", "item", "recipe_table.rs")

MAX_REQUIREMENTS = 15
MAX_RECIPES = 3700
INLINE_DEPTH_MAX = 6
FLAGS = [  # Recipe bool fields, in the bit order of the generated table
    ("needHoney", "RECIPE_NEED_HONEY"),
    ("needWater", "RECIPE_NEED_WATER"),
    ("needLava", "RECIPE_NEED_LAVA"),
    ("needTorchGodsFavor", "RECIPE_NEED_TORCH_GODS_FAVOR"),
    ("alchemy", "RECIPE_ALCHEMY"),
    ("needSnowBiome", "RECIPE_NEED_SNOW_BIOME"),
    ("needGraveyardBiome", "RECIPE_NEED_GRAVEYARD_BIOME"),
    ("needMechdusa", "RECIPE_NEED_MECHDUSA"),
    ("notDecraftable", "RECIPE_NOT_DECRAFTABLE"),
    ("crimson", "RECIPE_CRIMSON"),
    ("corruption", "RECIPE_CORRUPTION"),
]
FLAG_BIT = {name: 1 << k for k, (name, _) in enumerate(FLAGS)}
POST_STEPS = {  # named, recorded, not simulated (see the module docstring)
    "CreateReverseWallRecipes", "CreateReversePlatformRecipes", "CreateRequiredItemQuickLookups",
    "UpdateWhichItemsAreMaterials", "UpdateWhichItemsAreCrafted", "UpdateMaterialFieldForAllRecipes",
    "ShimmerTransforms.UpdateRecipeSets",
}


class Unknown(Exception):
    """A statement or expression the simulator does not know. Always a generator error."""


def f32(x):
    return struct.unpack("f", struct.pack("f", x))[0]


def i32(x):
    x &= 0xFFFFFFFF
    return x - (1 << 32) if x >= (1 << 31) else x


# ---------------------------------------------------------------- values and expressions

class Group:
    def __init__(self, name, reg_id, items):
        self.name = name
        self.reg_id = reg_id
        self.items = items  # Items list (duplicates kept, order kept)


class Recipe:
    def __init__(self):
        self.create = [0, 0]  # createItem (type, stack): a new Item() is type 0, stack 0
        self.req = [[0, 0] for _ in range(MAX_REQUIREMENTS)]
        self.groups = [-1] * MAX_REQUIREMENTS
        self.station = -1
        self.flags = {name: False for name, _ in FLAGS}
        self.shimmer = []


def set_default(t):
    """Item.SetDefaults(t) leaves type t and stack 1 (stack 0 for type 0; ResetStats sets 1, the type-0 branch sets 0)."""
    if t < 0:
        raise Unknown("SetDefaults of a negative id (netDefaults)")
    return [t, 0 if t == 0 else 1]


class State:
    def __init__(self, consts):
        self.consts = consts
        self.id_sets, _ = gid.load_id_sets(consts)
        self.groups = {}  # "RecipeGroups.X" -> Group
        self.group_list = []  # registration order
        self.current = Recipe()
        self.recipes = []
        self.tile_counts = {}  # tile -> [equivalent] (TileCountsAs)
        self.tile_pairs = []  # (tile, equivalent) in AddTileCountsAs call order
        self.tile_used = {}  # tile -> bool (TileUsedInRecipes)
        self.post = []
        self.counts = {"stmt": 0, "addrecipe": 0, "loop": 0, "inline": 0, "if": 0}

    def ev(self, node, env):
        k = node[0]
        if k == "int":
            return node[1]
        if k == "float":
            return f32(node[1])
        if k == "bool":
            return node[1]
        if k == "null":
            return None
        if k == "double":
            raise Unknown("double literal")
        if k == "id":
            name = node[1]
            if name in env:
                return env[name]
            if name in self.groups:
                return self.groups[name]
            if name in self.consts:
                return self.consts[name]
            raise Unknown("identifier " + name)
        if k == "index":
            name = node[1]
            idx = self.ev(node[2], env)
            if name in env:
                return checked(env[name], idx)
            key = name[len("ItemID.Sets."):] if name.startswith("ItemID.Sets.") else None
            if key in self.id_sets and self.id_sets[key][0] == "int":
                _, default, entries = self.id_sets[key]
                lookup = dict(entries)
                return lookup.get(idx, default)
            raise Unknown("index " + name)
        if k == "index2":
            name = node[1]
            if name not in env:
                raise Unknown("index2 " + name)
            return checked(checked(env[name], self.ev(node[2], env)), self.ev(node[3], env))
        if k == "preinc":
            name = node[1]
            if name not in env or not isinstance(env[name], int):
                raise Unknown("preinc " + name)
            env[name] = i32(env[name] + 1)
            return env[name]
        if k == "cast":
            v = self.ev(node[2], env)
            if node[1] == "int":
                if isinstance(v, float):
                    return int(v)  # truncation toward zero, as C# (int) of a float
                if isinstance(v, int):
                    return v
            if node[1] == "float":
                if isinstance(v, int):
                    return f32(float(v))
                if isinstance(v, float):
                    return v
            raise Unknown("cast " + node[1])
        if k == "un":
            v = self.ev(node[2], env)
            if node[1] == "neg" and isinstance(v, int) and not isinstance(v, bool):
                return i32(-v)
            if node[1] == "not" and isinstance(v, bool):
                return not v
            raise Unknown("unary")
        if k == "cond":
            c = self.ev(node[1], env)
            if not isinstance(c, bool):
                raise Unknown("condition type")
            return self.ev(node[2] if c else node[3], env)
        if k == "bin":
            a, b = self.ev(node[2], env), self.ev(node[3], env)
            if node[1] in ("==", "!=") and (a is None or b is None):
                return (a is b) if node[1] == "==" else (a is not b)
            return self.binop(node[1], a, b)
        if k == "call":
            name, args = node[1], node[2]
            if node[3]:
                raise Unknown("named call argument")
            if name.endswith(".GetPlaceholderItemType") and not args:
                obj = env.get(name[: -len(".GetPlaceholderItemType")])
                if not isinstance(obj, Group):
                    raise Unknown("placeholder of a non-group")
                return obj.items[0]
            if name.endswith(".GetLength") and len(args) == 1 and self.ev(args[0], env) == 0:
                arr = env.get(name[: -len(".GetLength")])
                if not isinstance(arr, list):
                    raise Unknown("GetLength of a non-array")
                return len(arr)
            raise Unknown("call " + name)
        raise Unknown("expression " + k)

    def binop(self, op, a, b):
        if isinstance(a, bool) or isinstance(b, bool):
            if op in ("&&", "||", "==", "!="):
                if op == "&&":
                    return a and b
                if op == "||":
                    return a or b
                return (a == b) if op == "==" else (a != b)
            raise Unknown("bool operator " + op)
        if isinstance(a, int) and isinstance(b, float) or isinstance(a, float) and isinstance(b, int):
            a, b = f32(float(a)), f32(float(b))
        if isinstance(a, float) and isinstance(b, float):
            if op in ("+", "-", "*", "/"):
                r = {"+": a + b, "-": a - b, "*": a * b, "/": a / b if b != 0 else None}[op]
                if r is None:
                    raise Unknown("float division by zero")
                return f32(r)
            return {"<": a < b, ">": a > b, "<=": a <= b, ">=": a >= b, "==": a == b, "!=": a != b}[op]
        if isinstance(a, int) and isinstance(b, int):
            if op == "+":
                return i32(a + b)
            if op == "-":
                return i32(a - b)
            if op == "*":
                return i32(a * b)
            if op in ("/", "%"):
                if b == 0:
                    raise Unknown("integer division by zero")
                q = abs(a) // abs(b)
                q = q if (a >= 0) == (b >= 0) else -q
                return i32(q) if op == "/" else i32(a - q * b)
            return {"<": a < b, ">": a > b, "<=": a <= b, ">=": a >= b, "==": a == b, "!=": a != b}[op]
        raise Unknown("operands of " + op)

    def value_int(self, node, env):
        v = self.ev(node, env)
        if isinstance(v, bool) or not isinstance(v, int):
            raise Unknown("int expected")
        return v


def checked(arr, idx):
    if not isinstance(arr, list) or isinstance(idx, bool) or not isinstance(idx, int):
        raise Unknown("array access")
    if idx < 0 or idx >= len(arr):
        raise Unknown("index out of range")
    return arr[idx]


class RParser(gid.ExprParser):
    """ExprParser plus `name[a, b]`, `++name` (as an index), and the dotted names the recipe code uses."""

    def primary(self):
        if self.peek() == "++":
            self.take("++")
            return ("preinc", self.take())
        tok = self.peek()
        if tok is not None and re.match(r"^[A-Za-z_]", tok):
            save = self.i
            name = self.take()
            while self.peek() == ".":
                self.take(".")
                name += "." + self.take()
            if self.peek() == "[":
                self.take("[")
                idx = [self.ternary()]
                while self.peek() == ",":
                    self.take(",")
                    idx.append(self.ternary())
                self.take("]")
                if len(idx) == 1:
                    return ("index", name, idx[0])
                if len(idx) == 2:
                    return ("index2", name, idx[0], idx[1])
                raise Unknown("index arity")
            self.i = save
        return super().primary()


def parse(text):
    try:
        return RParser(gid.tokenize(text)).parse()
    except gid.Unsupported as e:
        raise Unknown("expression " + text + " (" + str(e) + ")")


# ---------------------------------------------------------------- source

def split_args(text):
    text = text.strip()
    return [] if not text else [a.strip() for a in gid.split_top(text)]


def ints_of(text):
    return [int(x) for x in re.findall(r"-?\d+", text)]


def method_bodies(lines):
    return gid.load_item_methods(lines)


def load_groups(st, lines, methods):
    """SetupRecipeGroups: every statement is `RecipeGroups.X = new RecipeGroup(name, ids..).Register();`."""
    (lo, hi), = [ov["body"] for ov in methods["SetupRecipeGroups"]]
    pat = re.compile(r"^RecipeGroups\.(\w+) = new RecipeGroup\((.*)\)\.Register\(\);$")
    for k in range(lo, hi):
        s = lines[k].strip()
        if s in ("", "{", "}"):
            continue
        m = pat.match(s)
        if not m:
            raise Unknown(f"SetupRecipeGroups line {k + 1}: {s}")
        args = split_args(m.group(2))
        name_arg = args[0]
        if name_arg.startswith('"'):
            name = name_arg[1:-1]
        else:
            name = name_arg  # a language key (Lang.misc[85].Key, Lang.GetNPCNameValue(616)) kept as written
        items = []
        for a in args[1:]:
            if not re.match(r"^-?\d+$", a):
                raise Unknown("group id " + a)
            items.append(int(a))
        g = Group(name, len(st.group_list), items)
        st.group_list.append(g)
        st.groups["RecipeGroups." + m.group(1)] = g
    return len(st.group_list)


def find_static(methods, name):
    ovs = methods.get(name, [])
    if len(ovs) != 1:
        raise Unknown("method " + name + " not found once")
    return ovs[0]


# ---------------------------------------------------------------- execution

class Runner:
    def __init__(self, st, lines, methods):
        self.st = st
        self.lines = lines
        self.methods = methods
        self.depth = 0

    def statements(self, lo, hi, env):
        i = lo
        while i < hi:
            i = self.statement(i, hi, env)

    def span(self, i, hi):
        """The statement starting at line i, joined over lines up to its ';' (or a block head)."""
        text = self.lines[i].strip()
        j = i
        while not text.endswith(";") and j + 1 < hi:
            j += 1
            text += " " + self.lines[j].strip()
        return text, j

    def statement(self, i, hi, env):
        st = self.st
        st.counts["stmt"] += 1
        s = self.lines[i].strip()
        if s in ("", "{", "}"):
            return i + 1
        m = re.match(r"^for \(int (\w+) = (.+?); \1 (<=|<) (.+?); \1\+\+\)$", s)
        if m:
            return self.loop(i, m, env)
        m = re.match(r"^if \((.+)\)$", s)
        if m:
            return self.if_block(i, m, env)
        if s.startswith("foreach (RecipeGroup value in RecipeGroup.recipeGroups.Values)"):
            close = gid.block_close(self.lines, i)
            body = [self.lines[k].strip() for k in range(i + 1, close + 1) if self.lines[k].strip() not in ("", "{", "}")]
            if body != ["value.SortDecraftingEntries();"]:
                raise Unknown("foreach body: " + " ".join(body))
            st.post.append("SortDecraftingEntries (per group, decraft ids; Rust)")
            return close + 1
        text, j = self.span(i, hi)
        if not text.endswith(";"):
            raise Unknown("statement without ';': " + text)
        self.simple(text[:-1].strip(), env)
        return j + 1

    def loop(self, i, m, env):
        st = self.st
        st.counts["loop"] += 1
        var, start_t, op, end_t = m.group(1), m.group(2), m.group(3), m.group(4)
        if self.lines[i + 1].strip() != "{":
            raise Unknown("loop without block")
        close = gid.block_close(self.lines, i + 1)
        if var in env:
            raise Unknown("loop variable shadows " + var)
        env[var] = st.value_int(parse(start_t), env)
        while True:
            bound = st.value_int(parse(end_t), env)
            cond = env[var] <= bound if op == "<=" else env[var] < bound
            if not cond:
                break
            self.statements(i + 2, close, env)
            env[var] = i32(env[var] + 1)
        del env[var]
        return close + 1

    def if_block(self, i, m, env):
        st = self.st
        st.counts["if"] += 1
        if self.lines[i + 1].strip() != "{":
            raise Unknown("if without block")
        close = gid.block_close(self.lines, i + 1)
        if close + 1 < len(self.lines) and self.lines[close + 1].strip().startswith("else"):
            raise Unknown("else branch")
        cond = st.ev(parse(m.group(1)), env)
        if not isinstance(cond, bool):
            raise Unknown("if condition type")
        if cond:
            self.statements(i + 2, close, env)
        return close + 1

    def simple(self, t, env):
        st = self.st
        m = re.match(r"^Recipe (\w+) = currentRecipe$", t)
        if m:
            env[m.group(1)] = st.current
            return
        m = re.match(r"^int\[,\] (\w+) = new int\[(\d+), (\d+)\] ?\{(.*)\}$", t)
        if m:
            rows, cols = int(m.group(2)), int(m.group(3))
            body = m.group(4)
            parts = re.findall(r"\{([^{}]*)\}", body)
            if len(parts) != rows or re.sub(r"\{[^{}]*\}|[\s,]", "", body):
                raise Unknown("2D initializer shape")
            table = []
            for p in parts:
                vals = [st.value_int(parse(x), env) for x in split_args(p)]
                if len(vals) != cols:
                    raise Unknown("2D initializer row length")
                table.append(vals)
            env[m.group(1)] = table
            return
        m = re.match(r"^int\[\] (\w+) = new int\[(\d+)\] ?\{(.*)\}$", t)
        if m:
            n = int(m.group(2))
            vals = [st.value_int(parse(x), env) for x in split_args(m.group(3))]
            if len(vals) != n:
                raise Unknown("array initializer length")
            env[m.group(1)] = vals
            return
        m = re.match(r"^(int|float|bool) (\w+) = (.+)$", t)
        if m:
            v = st.ev(parse(m.group(3)), env)
            if m.group(1) == "int" and not (isinstance(v, int) and not isinstance(v, bool)):
                raise Unknown("int local from non-int")
            if m.group(1) == "float" and not isinstance(v, float):
                raise Unknown("float local from non-float")
            if m.group(1) == "bool" and not isinstance(v, bool):
                raise Unknown("bool local from non-bool")
            if m.group(2) in env:
                raise Unknown("redeclared local " + m.group(2))
            env[m.group(2)] = v
            return
        m = re.match(r"^(\w+)\[(.+)\] = (.+)$", t)
        if m and m.group(1) in env:
            arr = env[m.group(1)]
            idx = st.value_int(parse(m.group(2)), env)
            v = st.value_int(parse(m.group(3)), env)
            if not isinstance(arr, list) or idx < 0 or idx >= len(arr) or isinstance(arr[idx], list):
                raise Unknown("array store")
            arr[idx] = v
            return
        m = re.match(r"^(\w+) = (.+)$", t)
        if m and m.group(1) in env and not isinstance(env[m.group(1)], (list, Recipe)):
            v = st.ev(parse(m.group(2)), env)
            if not isinstance(v, type(env[m.group(1)])) or isinstance(v, bool) != isinstance(env[m.group(1)], bool):
                raise Unknown("local assignment type")
            env[m.group(1)] = v
            return
        if t.startswith("currentRecipe."):
            self.recipe_statement(st.current, t[len("currentRecipe."):], env)
            return
        m = re.match(r"^(\w+)\.SetIngredients\((.*)\)$", t)
        if m and isinstance(env.get(m.group(1)), Recipe):
            self.set_ingredients(env[m.group(1)], m.group(2), env)
            return
        m = re.match(r"^Array\.Clear\((\w+), 0, .*\)$", t)
        if m:
            if m.group(1) == "TileUsedInRecipes":
                st.tile_used.clear()
            elif m.group(1) == "TileCountsAs":
                st.tile_counts.clear()
            else:
                raise Unknown("Array.Clear " + m.group(1))
            return
        m = re.match(r"^(\w+)\((.*)\)$", t)
        if m:
            self.call(m.group(1), m.group(2), env)
            return
        if t == "ShimmerTransforms.UpdateRecipeSets()":
            st.post.append(t)
            return
        raise Unknown("statement: " + t)

    def recipe_statement(self, r, t, env):
        st = self.st
        m = re.match(r"^createItem\.SetDefaults\((.+)\)$", t)
        if m:
            r.create = set_default(st.value_int(parse(m.group(1)), env))
            return
        m = re.match(r"^createItem\.stack = (.+)$", t)
        if m:
            r.create[1] = st.value_int(parse(m.group(1)), env)
            return
        m = re.match(r"^requiredItem\[(.+)\]\.SetDefaults\((.+)\)$", t)
        if m:
            k = self.slot(m.group(1), env)
            r.req[k] = set_default(st.value_int(parse(m.group(2)), env))
            return
        m = re.match(r"^requiredItem\[(.+)\]\.stack = (.+)$", t)
        if m:
            k = self.slot(m.group(1), env)
            r.req[k][1] = st.value_int(parse(m.group(2)), env)
            return
        m = re.match(r"^requiredTile = (.+)$", t)
        if m:
            r.station = st.value_int(parse(m.group(1)), env)
            return
        m = re.match(r"^SetCraftingStation\((.+)\)$", t)
        if m:
            r.station = st.value_int(parse(m.group(1)), env)
            return
        m = re.match(r"^SetIngredients\((.*)\)$", t)
        if m:
            self.set_ingredients(r, m.group(1), env)
            return
        m = re.match(r"^RequireGroup\((.+)\)$", t)
        if m:
            g = st.ev(parse(m.group(1)), env)
            if not isinstance(g, Group):
                raise Unknown("RequireGroup argument")
            for k in range(MAX_REQUIREMENTS):
                if r.groups[k] == -1:
                    r.groups[k] = g.reg_id
                    break
            return
        m = re.match(r"^AddCustomShimmerResult\((.+)\)$", t)
        if m:
            args = split_args(m.group(1))
            if len(args) not in (1, 2):
                raise Unknown("AddCustomShimmerResult arity")
            item = st.value_int(parse(args[0]), env)
            stack = st.value_int(parse(args[1]), env) if len(args) == 2 else 1
            r.shimmer.append((item, stack))
            return
        m = re.match(r"^(\w+) = true$", t)
        if m and m.group(1) in FLAG_BIT:
            r.flags[m.group(1)] = True
            return
        if t == "AddRecipe()":
            self.add_recipe()
            return
        raise Unknown("currentRecipe." + t)

    def slot(self, text, env):
        k = self.st.value_int(parse(text), env)
        if k < 0 or k >= MAX_REQUIREMENTS:
            raise Unknown("requiredItem slot out of range")
        return k

    def set_ingredients(self, r, args_text, env):
        st = self.st
        v = st.ev(parse(args_text), env) if args_text.strip() and re.match(r"^\w+$", args_text.strip()) else None
        if isinstance(v, list):
            vals = list(v)
        else:
            vals = [st.value_int(parse(a), env) for a in split_args(args_text)]
        if len(vals) == 1:
            vals = [vals[0], 1]
        if len(vals) % 2 != 0:
            raise Unknown("SetIngredients: bad ingredients amount")
        for k in range(0, len(vals), 2):
            slot = k // 2
            if slot >= MAX_REQUIREMENTS:
                raise Unknown("SetIngredients: more than 15 slots")
            r.req[slot] = set_default(vals[k])
            r.req[slot][1] = vals[k + 1]

    def add_recipe(self):
        st = self.st
        st.counts["addrecipe"] += 1
        r = st.current
        if r.station == 13:
            r.flags["alchemy"] = True
        if len(st.recipes) >= MAX_RECIPES:
            raise Unknown("more than maxRecipes (3700) recipes")
        st.recipes.append(r)
        if r.station >= 0:
            st.tile_used[r.station] = True
        st.current = Recipe()

    def call(self, name, args_text, env):
        st = self.st
        if name == "AddTileCountsAs":
            args = split_args(args_text)
            if len(args) != 2:
                raise Unknown("AddTileCountsAs arity")
            tile = st.value_int(parse(args[0]), env)
            equivalent = st.value_int(parse(args[1]), env)
            st.tile_counts.setdefault(tile, []).append(equivalent)
            st.tile_pairs.append((tile, equivalent))
            return
        if name == "AddRecipe":
            if args_text.strip():
                raise Unknown("AddRecipe with arguments")
            self.add_recipe()
            return
        if name in POST_STEPS:
            st.post.append(name)
            return
        if name == "SetupTileInheritance":
            self.inline(name, [], {})
            return
        if name == "UpdateInheritedTilesUsedInRecipes":
            self.inherit_tiles()
            return
        if name.startswith("Add") and name.endswith("Furniture") or name == "AddCritterStatueRecipe" \
                or name == "AddStandardFurnitureSetRecipes" or name == "AddAshWoodFurnitureArmorAndItems":
            self.inline(name, split_args(args_text), env)
            return
        raise Unknown("call " + name)

    def inline(self, name, arg_texts, caller_env):
        st = self.st
        st.counts["inline"] += 1
        if self.depth >= INLINE_DEPTH_MAX:
            raise Unknown("inline depth")
        ov_list = self.methods.get(name)
        if not ov_list:
            raise Unknown("method " + name + " not in Recipe.cs")
        chosen = None
        for ov in ov_list:
            required = sum(1 for p in ov["params"] if p[2] is None)
            if required <= len(arg_texts) <= len(ov["params"]):
                chosen = ov
                break
        if chosen is None:
            raise Unknown("arity of " + name)
        env = {}
        for k, (ty, pname, default) in enumerate(chosen["params"]):
            if k < len(arg_texts):
                env[pname] = st.ev(parse(arg_texts[k]), caller_env) if ty != "Recipe" else None
            elif default is not None:
                env[pname] = None if default == "null" else st.value_int(parse(default), env)
            else:
                raise Unknown("missing argument")
        self.depth += 1
        try:
            lo, hi = chosen["body"]
            self.statements(lo, hi, env)
        finally:
            self.depth -= 1

    def inherit_tiles(self):
        st = self.st
        used = st.tile_used

        def inherited(tile):
            if used.get(tile, False):
                return True
            for eq in st.tile_counts.get(tile, []):
                if inherited(eq):
                    return True
            return False

        for tile in sorted(st.tile_counts):
            used[tile] = inherited(tile)
        st.post.append("UpdateInheritedTilesUsedInRecipes (simulated)")


def load_platform_tiles():
    text = open(TILE_CS, encoding="utf-8").read()
    m = re.search(r"public static bool\[\] Platforms = Factory\.CreateBoolSet\(([^)]*)\);", text)
    if not m:
        raise SystemExit("TileID.Sets.Platforms not found")
    return sorted(set(ints_of(m.group(1))))


def build():
    lines = open(RECIPE_CS, encoding="utf-8").read().split("\n")
    consts, _, _ = gid.load_constants()
    methods = method_bodies(lines)
    st = State(consts)
    for name in ("SetupRecipeGroups", "SetupRecipes", "SetupTileInheritance"):
        find_static(methods, name)
    load_groups(st, lines, methods)
    r = Runner(st, lines, methods)
    lo, hi = find_static(methods, "SetupRecipes")["body"]
    r.statements(lo, hi, {})
    return st


def rust_group_name(name):
    return name.replace("\\", "\\\\").replace('"', '\\"')


def render(st):
    rows = []
    for idx, rec in enumerate(st.recipes):
        ings = []
        ended = False
        for slot in rec.req:
            if slot[0] == 0:
                ended = True
                if slot[1] != 0:
                    raise SystemExit(f"recipe {idx}: an air slot with a stack")
                continue
            if ended:
                raise SystemExit(f"recipe {idx}: an ingredient after an air slot")
            ings.append((slot[0], slot[1]))
        groups = []
        ended = False
        for g in rec.groups:
            if g == -1:
                ended = True
                continue
            if ended:
                raise SystemExit(f"recipe {idx}: an accepted group after -1")
            groups.append(g)
        flags = sum(FLAG_BIT[n] for n, v in rec.flags.items() if v)
        rows.append((rec.create[0], rec.create[1], ings, groups, rec.station, flags, rec.shimmer))
    platform = load_platform_tiles()
    tiles_used = sorted(t for t, v in st.tile_used.items() if v)
    body = []
    body.append("//! GENERATED by tools/gen-recipes.py from pristine Recipe.cs (`SetupRecipeGroups`, `SetupTileInheritance`,")
    body.append("//! `SetupRecipes` and its furniture helpers) and ID/TileID.cs (`TileID.Sets.Platforms`). Do not edit (plans/59 step 5).")
    body.append("//!")
    body.append("//! `RECIPE_ROWS` is the `AddRecipe` order of pristine's `SetupRecipes`. Not in this table: the reverse recipes")
    body.append("//! (`CreateReverseWallRecipes`, `CreateReversePlatformRecipes`), which read item defaults and are added by")
    body.append("//! `item::recipe` in pristine's order; the derived sets (`UpdateWhichItemsAre*`, quick lookups, shimmer sets)")
    body.append("//! are computed there too. Post-steps the generator records by name: " + "; ".join(st.post))
    body.append("")
    body.append("#![allow(clippy::all)]")
    body.append("")
    body.append("/// One `RecipeGroup` (`RecipeGroups.X`). Its `RegisteredId` is its index in `RECIPE_GROUPS`. `items` keeps the")
    body.append("/// pristine `Items` order, with duplicates (`GetPlaceholderItemType` is `items[0]`).")
    body.append("pub struct RecipeGroupDef {")
    body.append("    pub name: &'static str,")
    body.append("    pub items: &'static [i32],")
    body.append("}")
    body.append("")
    body.append("/// One `Recipe`: result and ingredients are `(type, stack)`, an ingredient slot holds the item after `SetDefaults`")
    body.append("/// and the stack the recipe gave it. `groups` are `RegisteredId`s, in `acceptedGroups` order. `station` is")
    body.append("/// `requiredTile` (-1: none). `shimmer` is `customShimmerResults` (empty: null). `flags` is the `RECIPE_*` bits.")
    body.append("pub struct RecipeRow {")
    body.append("    pub result: (i32, i32),")
    body.append("    pub ingredients: &'static [(i32, i32)],")
    body.append("    pub groups: &'static [i32],")
    body.append("    pub station: i32,")
    body.append("    pub flags: u16,")
    body.append("    pub shimmer: &'static [(i32, i32)],")
    body.append("}")
    body.append("")
    for name, bit in FLAGS:
        body.append(f"pub const {bit}: u16 = {FLAG_BIT[name]};")
    body.append("")
    body.append("pub static RECIPE_GROUPS: &[RecipeGroupDef] = &[")
    for g in st.group_list:
        items = ", ".join(str(x) for x in g.items)
        body.append(f'    RecipeGroupDef {{ name: "{rust_group_name(g.name)}", items: &[{items}] }},')
    body.append("];")
    body.append("")
    body.append("pub static RECIPE_ROWS: &[RecipeRow] = &[")
    for (rt, rs, ings, groups, station, flags, shimmer) in rows:
        ing_text = ", ".join(f"({a}, {b})" for a, b in ings)
        grp_text = ", ".join(str(x) for x in groups)
        shim_text = ", ".join(f"({a}, {b})" for a, b in shimmer)
        body.append(f"    RecipeRow {{ result: ({rt}, {rs}), ingredients: &[{ing_text}], groups: &[{grp_text}], "
                    f"station: {station}, flags: {flags}, shimmer: &[{shim_text}] }},")
    body.append("];")
    body.append("")
    body.append("/// `TileCountsAs` pairs (`AddTileCountsAs(tile, equivalent)`), in pristine order.")
    body.append("pub static TILE_COUNTS_AS: &[(i32, i32)] = &[")
    for tile, eq in st.tile_pairs:
        body.append(f"    ({tile}, {eq}),")
    body.append("];")
    body.append("")
    body.append("/// `TileUsedInRecipes` after `UpdateInheritedTilesUsedInRecipes`: the tiles some recipe uses, directly or by")
    body.append("/// inheritance (sorted).")
    body.append("pub static TILES_USED_IN_RECIPES: &[i32] = &[" + ", ".join(str(t) for t in tiles_used) + "];")
    body.append("")
    body.append("/// `TileID.Sets.Platforms` (sorted): the tiles `CreateReversePlatformRecipes` checks.")
    body.append("pub static PLATFORM_TILES: &[i32] = &[" + ", ".join(str(t) for t in platform) + "];")
    return "\n".join(body) + "\n", rows


def main():
    check = "--check" in sys.argv
    verbose = "-v" in sys.argv
    try:
        st = build()
    except Unknown as e:
        print(f"gen-recipes: ERROR: {e}", file=sys.stderr)
        sys.exit(1)
    text, rows = render(st)
    type0 = [i for i, row in enumerate(rows) if row[0] == 0]
    print(f"groups: {len(st.group_list)}; recipes (AddRecipe rows): {len(rows)} (cap {MAX_RECIPES}); "
          f"tile inheritance pairs: {sum(len(v) for v in st.tile_counts.values())}; "
          f"tiles used: {sum(1 for v in st.tile_used.values() if v)}")
    print(f"statements: {st.counts['stmt']}, loops: {st.counts['loop']}, inlined calls: {st.counts['inline']}, "
          f"if blocks: {st.counts['if']}, unknown: 0")
    print(f"result-type-0 rows: {len(type0)}; rows without ingredients: {sum(1 for r in rows if not r[2])}")
    if verbose:
        for i in type0:
            print("type-0 row", i, "station", rows[i][4], "ingredients", rows[i][2])
    if check:
        cur = open(OUT, encoding="utf-8").read() if os.path.exists(OUT) else ""
        if cur != text:
            print(f"{OUT} would change", file=sys.stderr)
            sys.exit(1)
        print("recipe table is current")
        return
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(text)
    print("wrote", OUT)


if __name__ == "__main__":
    main()
