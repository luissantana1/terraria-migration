#!/usr/bin/env python3
"""GENERATED-SOURCE TOOL (plans/59 ABI 41): `Chest.SetupShop(type)` as data.

Reads pristine Chest.cs (read only) and emits rust/crates/terraria_rs/src/item/shop_table.rs: the body of SetupShop as
op trees over `shop.rs`'s interpreter. The body is a builder: `array[num].SetDefaults(id); num++;` rows, `shopCustomPrice`
and `shopSpecialCurrency` (both outside the ItemRecord), `if`/`else`/`while`/`for`/`switch` on flags, moon phase, bosses,
zones and the inventory, a 64-bit coin total, and `Item.buyPrice`.

Every read of the player, the world, the NPCs and the bestiary is an input: `ShopAtom` (ints, bools and floats) and
`ShopCall` (calls with int arguments). Their names are generated from the pristine paths; the production bridge must
implement every variant. Any unknown construct is an error (no silent rows).

Usage: gen-shop.py [--check]
"""
import importlib.util
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PRISTINE = os.path.join(os.path.dirname(ROOT), "terraria-reference", "decompiled-pristine", "Terraria")
CHEST_CS = os.path.join(PRISTINE, "Chest.cs")
OUT = os.path.join(ROOT, "rust", "crates", "terraria_rs", "src", "item", "shop_table.rs")

_spec = importlib.util.spec_from_file_location("gen_item_defaults", os.path.join(ROOT, "tools", "gen-item-defaults.py"))
_gid = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_gid)


class Unsupported(Exception):
    pass


TOKEN_RE = re.compile(
    r"\s*(?:"
    r"(\d+\.\d+f?|\d+f)"  # float
    r"|(\d+[Ll]?)"  # int or long (an L suffix, or a value past int's range, is a long)
    r"|([A-Za-z_][A-Za-z_0-9]*(?:\.[A-Za-z_][A-Za-z_0-9]*)*)"  # dotted identifier
    r"|(=>|==|!=|<=|>=|&&|\|\||<<|>>|\+=|-=|\*=|/=|\|=|&=|\+\+|--|[-+*/%<>=!&|^?:;,(){}\[\].])"
    r")"
)


def tokenize(text):
    text = re.sub(r"//[^\n]*", "", text)
    # `Main.player[Main.myPlayer].X` is the local player's X: one dotted path (the player is the only indexed object).
    text = text.replace("Main.player[Main.myPlayer].", "Main.player.")
    out = []
    pos = 0
    text = text.rstrip()
    while pos < len(text):
        if text[pos].isspace():
            pos += 1
            continue
        m = TOKEN_RE.match(text, pos)
        if not m:
            raise Unsupported(f"cannot tokenize at {text[pos:pos+30]!r}")
        pos = m.end()
        if m.group(1):
            out.append(("float", m.group(1)))  # 'f' suffix: float; without: double
        elif m.group(2):
            raw = m.group(2)
            v = int(raw.rstrip("Ll"))
            is_long = raw[-1] in "Ll" or v > 2147483647
            out.append(("long" if is_long else "int", v))
        elif m.group(3):
            out.append(("id", m.group(3)))
        else:
            out.append(("op", m.group(4)))
    return out


# Paths that name a player, the local player, the world or the NPC state: their members become ShopAtom variants.
PLAYER_PREFIXES = ("Main.player[Main.myPlayer].", "Main.LocalPlayer.", "localPlayer.")
ALIASES = {"localPlayer": "Main.LocalPlayer"}


def call_name(path):
    """`NPC.AnyNPCs` -> `NPCAnyNPCs`; `BestiaryGirl_IsFairyTorchAvailable` -> `BestiaryGirlIsFairyTorchAvailable`."""
    return "".join(x[:1].upper() + x[1:] for x in re.split(r"[._]+", path) if x)


def atom_name(path):
    """`Main.hardMode` -> `MainHardMode`; a path under the player becomes `Player...`."""
    p = path
    for pre, rep in (("Main.player[Main.myPlayer].", "PlayerOf."), ("Main.LocalPlayer.", "LocalPlayer."), ("localPlayer.", "LocalPlayer.")):
        if p.startswith(pre):
            p = rep + p[len(pre):]
            break
    parts = re.split(r"[.\[\]]+", p)
    return "".join(x[:1].upper() + x[1:] for x in parts if x)


def cs_path(path):
    """The C# text of a pristine read: the tokenizer folded `Main.player[Main.myPlayer].` to `Main.player.`, and
    `localPlayer` (a local of SetupShop) is `Main.LocalPlayer`."""
    if path.startswith("Main.player."):
        return "Main.player[Main.myPlayer]." + path[len("Main.player."):]
    if path.startswith("localPlayer."):
        return "Main.LocalPlayer." + path[len("localPlayer."):]
    return path


class Parser:
    def __init__(self, toks, consts):
        self.t = toks
        self.i = 0
        self.consts = consts
        self.locals = {}
        self.atoms = {}  # name -> kind ("Bool", "Int", "Long", "Float", "Double")
        self.atom_src = {}  # name -> the C# expression that reads it (ShopPack.g.cs evaluates it)
        self.calls = {}  # name -> (arity, kind)
        self.report_names = set()
        self.local_types = {}  # slot -> "int" | "long" | "bool" | "float" | "double"

    def peek(self, k=0):
        j = self.i + k
        return self.t[j] if j < len(self.t) else ("eof", None)

    def val(self, k=0):
        return self.peek(k)[1]

    def take(self, want=None):
        tok = self.peek()
        if want is not None and tok[1] != want:
            raise Unsupported(f"expected {want!r} got {tok[1]!r} at token {self.i}")
        self.i += 1
        return tok[1]

    def record_call(self, name, arity, kind):
        if name in self.calls and self.calls[name] != (arity, kind):
            raise Unsupported(f"call {name} with two shapes")
        self.calls[name] = (arity, kind)

    def slot(self, name):
        if name not in self.locals:
            self.locals[name] = len(self.locals)
        return self.locals[name]

    def declare(self, name, ty):
        s = self.slot(name)
        self.local_types[s] = ty
        return s

    # ---- statements
    def block(self):
        self.take("{")
        out = []
        while self.val() != "}":
            s = self.stmt()
            if s is not None:
                out.append(s)
        self.take("}")
        return out

    def body(self):
        if self.val() == "{":
            return self.block()
        s = self.stmt()
        return [] if s is None else [s]

    def stmt(self):
        v = self.val()
        if v == "{":
            return ("block", self.block())
        if v == "if":
            self.take("if")
            self.take("(")
            c = self.expr()
            self.take(")")
            then = self.body()
            els = []
            if self.val() == "else":
                self.take("else")
                els = self.body()
            return ("if", c, then, els)
        if v == "while":
            self.take("while")
            self.take("(")
            c = self.expr()
            self.take(")")
            return ("while", c, self.body())
        if v == "for":
            self.take("for")
            self.take("(")
            init = self.simple()
            self.take(";")
            c = self.expr()
            self.take(";")
            step = self.simple()
            self.take(")")
            return ("for", init, c, step, self.body())
        if v == "switch":
            return self.switch()
        if v in ("break", "continue", "return"):
            self.take(v)
            self.take(";")
            return (v,)
        if v == ";":
            self.take(";")
            return None
        s = self.simple()
        if self.val() == ";":
            self.take(";")
        return s

    def simple(self):
        v = self.val()
        if v in ("int", "long", "bool", "float", "double"):
            self.take()
            name = self.take()
            s = self.declare(name, v)
            if self.val() == "=":
                self.take("=")
                return ("set", s, self.expr(), v)
            zero = {"int": ("int", 0), "long": ("long", 0), "bool": ("bool", False), "float": ("float", "0f"), "double": ("float", "0")}[v]
            return ("set", s, zero, v)
        if v in ("Player", "Item") and self.peek(1)[1] in ("localPlayer", "array", "[") :
            # `Player localPlayer = Main.LocalPlayer;` and `Item[] array = item;`: aliases, no statement.
            if v == "Item":
                self.take("Item")
                self.take("[")
                self.take("]")
                self.take()
                self.take("=")
                self.take()
                return ("alias_items",)
            self.take()
            self.take()
            self.take("=")
            self.take()
            return None
        if v[:1].isupper() and self.peek(1)[0] == "id" and self.val(2) == "=" and self.val(3) == "Main.GetBestiaryProgressReport":
            # `BestiaryUnlockProgressReport report = Main.GetBestiaryProgressReport();`: a report alias (its reads are inputs).
            self.take()
            name = self.take()
            self.take("=")
            self.take()
            self.take("(")
            self.take(")")
            self.report_names.add(name)
            return None
        if v == "_":
            self.take("_")
            self.take("=")
            if self.val() == "Main.LocalPlayer.currentShoppingSettings" and self.val(1) == ";":
                # a discard of a struct field read (a null check of the local player): no effect, no atom
                self.take()
                return None
            e = self.expr()
            if e[0] != "atom":
                raise Unsupported("discard of a non-atom")
            return None
        if v == "for":
            raise Unsupported("for in simple")
        # `array[e].SetDefaults(e)`, `array[e].field = e`, `array[e] = new Item()`
        if v == "array":
            self.take("array")
            self.take("[")
            idx = self.expr()
            self.take("]")
            if self.val() == "=" and self.val(1) == "new":
                self.take("=")
                self.take("new")
                self.take("Item")
                self.take("(")
                self.take(")")
                return ("clear", idx)
            self.take(".")
            field = self.take()
            if field == "SetDefaults":
                self.take("(")
                item = self.expr()
                self.take(")")
                return ("stock", idx, item)
            if field in ("shopCustomPrice", "shopSpecialCurrency"):
                self.take("=")
                e = self.expr()
                return ("price" if field == "shopCustomPrice" else "currency", idx, e)
            if field == "isAShopItem":
                # the record's `is_a_shop_item` (a bool field of ItemRecord)
                self.take("=")
                e = self.expr()
                return ("shopflag", idx, e)
            raise Unsupported(f"array field {field}")
        kind, name = self.peek()
        if kind == "id" and self.peek(1)[1] in ("++", "--"):
            self.take()
            op = self.take()
            s = self.slot(name)
            return ("set", s, ("bin", "+" if op == "++" else "-", ("local", s), ("int", 1)), self.local_types[s])
        if kind == "id" and self.peek(1)[1] in ("=", "+=", "-=", "*=", "/=", "|=", "&="):
            if name not in self.locals:
                raise Unsupported(f"assignment to unknown local {name}")
            self.take()
            op = self.take()
            s = self.locals[name]
            rhs = self.expr()
            if op == "=":
                return ("set", s, rhs, self.local_types[s])
            return ("set", s, ("bin", op[0], ("local", s), rhs), self.local_types[s])
        if v == "SetupShop":
            raise Unsupported("nested SetupShop")
        raise Unsupported(f"unknown statement starting {v!r}")

    def switch(self):
        self.take("switch")
        self.take("(")
        subj = self.expr()
        self.take(")")
        self.take("{")
        cases = []
        default = []
        while self.val() != "}":
            labels = []
            is_default = False
            while self.val() in ("case", "default"):
                if self.val() == "case":
                    self.take("case")
                    labels.append(self.const_value(self.take()))
                else:
                    self.take("default")
                    is_default = True
                self.take(":")
            body = []
            while self.val() not in ("case", "default", "}"):
                s = self.stmt()
                if s is not None:
                    body.append(s)
            if body and not terminates(body):
                raise Unsupported("case body falls through")
            if is_default:
                default = body
            if labels:
                cases.append((labels, body))
        self.take("}")
        return ("switch", subj, cases, default)

    def const_value(self, tok):
        if isinstance(tok, int):
            return tok
        if re.fullmatch(r"-?\d+", tok):
            return int(tok)
        if tok in self.consts:
            return self.consts[tok]
        raise Unsupported(f"unknown constant {tok}")

    # ---- expressions
    def expr(self):
        return self.cond()

    def cond(self):
        c = self.lor()
        if self.val() == "?":
            self.take("?")
            a = self.expr()
            self.take(":")
            b = self.expr()
            return ("cond", c, a, b)
        return c

    def binlevel(self, ops, sub):
        left = sub()
        while self.val() in ops:
            op = self.take()
            right = sub()
            left = ("logic" if op in ("&&", "||") else "bin", op, left, right)
        return left

    def lor(self):
        return self.binlevel(("||",), self.land)

    def land(self):
        return self.binlevel(("&&",), self.bor)

    def bor(self):
        return self.binlevel(("|",), self.band)

    def band(self):
        return self.binlevel(("&",), self.equality)

    def equality(self):
        return self.binlevel(("==", "!="), self.relational)

    def relational(self):
        return self.binlevel(("<", "<=", ">", ">="), self.additive)

    def additive(self):
        return self.binlevel(("+", "-"), self.multiplicative)

    def multiplicative(self):
        return self.binlevel(("*", "/", "%"), self.unary)

    def unary(self):
        v = self.val()
        if v == "!":
            self.take("!")
            return ("not", self.unary())
        if v == "-" and self.peek(1)[0] in ("int", "long"):
            self.take("-")
            kind, value = self.peek()
            self.take()
            return (kind, -value)
        if v == "(" and self.peek(1)[1] in ("long", "int", "float", "double") and self.peek(2)[1] == ")":
            self.take("(")
            kind = self.take()
            self.take(")")
            e = self.unary()
            return ("cast", kind, e)
        return self.postfix()

    def postfix(self):
        return self.primary()

    def primary(self):
        kind, v = self.peek()
        if kind in ("int", "long"):
            self.take()
            return (kind, v)
        if kind == "float":
            self.take()
            return ("float", v)  # 'f' suffix: float; without: double
        if v == "(":
            self.take("(")
            e = self.expr()
            self.take(")")
            return e
        if v in ("true", "false"):
            self.take()
            return ("bool", v == "true")
        if kind == "id":
            if v == "item" or v == "array":
                raise Unsupported("item array read")
            if v in self.locals:
                self.take()
                if self.val() == "++":
                    self.take("++")
                    return ("postinc", self.locals[v])
                return ("local", self.locals[v])
            if v == "maxItems":
                self.take()
                self.atoms["MaxItems"] = KIND_OVERRIDES["MaxItems"]
                self.atom_src["MaxItems"] = "maxItems"
                return ("atom", "MaxItems", KIND_OVERRIDES["MaxItems"])
            if self.peek(1)[1] == "(" and v != "SetupShop":
                # a call: a dotted name followed by arguments
                self.take()
                self.take("(")
                args = []
                while self.val() != ")":
                    if self.val() == "Main.LocalPlayer.Center.ToTileCoordinates16" and self.val(1) == "(":
                        # a Point16 argument: its two coordinates, as two int atoms
                        self.take()
                        self.take("(")
                        self.take(")")
                        for axis in ("X", "Y"):
                            name = f"LocalPlayerCenterTileCoordinates{axis}"
                            self.atoms[name] = KIND_OVERRIDES[name]
                            self.atom_src[name] = f"((int)Main.LocalPlayer.Center.ToTileCoordinates16().{axis})"
                            args.append(("atom", name, KIND_OVERRIDES[name]))
                    else:
                        args.append(self.expr())
                    if self.val() == ",":
                        self.take(",")
                self.take(")")
                if v == "Item.buyPrice":
                    return ("buyprice", args)
                name = call_name(v)
                kind = call_kind(name, v if "." in v else None)
                self.record_call(name, len(args), kind)
                return ("call", name, args, kind)
            if v == "CustomCurrencyID.DefenderMedals":
                # `public static int DefenderMedals`, assigned when the currency registers: a runtime input, not a constant.
                self.take()
                self.atoms["CustomCurrencyIdDefenderMedals"] = KIND_OVERRIDES["CustomCurrencyIdDefenderMedals"]
                self.atom_src["CustomCurrencyIdDefenderMedals"] = "CustomCurrencyID.DefenderMedals"
                return ("atom", "CustomCurrencyIdDefenderMedals", KIND_OVERRIDES["CustomCurrencyIdDefenderMedals"])
            if v.startswith("CustomCurrencyID.") or v.startswith("ItemID.") or v.startswith("NPCID.") or v.startswith("TileID."):
                self.take()
                return ("int", self.const_value(v))
            # field and property paths
            path = v
            self.take()
            head = path.split(".", 1)[0]
            if "." in path and head in self.report_names:
                field = path.split(".", 1)[1]
                if field != "CompletionPercent":
                    raise Unsupported(f"BestiaryUnlockProgressReport.{field}: only CompletionPercent is typed")
                name = "BestiaryReportCompletionPercent"
                self.atoms[name] = KIND_OVERRIDES[name]
                self.atom_src[name] = "Main.GetBestiaryProgressReport().CompletionPercent"
                return ("atom", name, KIND_OVERRIDES[name])
            if path in ALIASES:
                path = ALIASES[path]
            # indexed inventory reads: `Main.player[Main.myPlayer].inventory[k].stack`
            if self.val() == "[" and path.startswith("Main.player.") and path.endswith("inventory"):
                self.take("[")
                k = self.expr()
                self.take("]")
                self.take(".")
                field = self.take()
                name = f"InventoryOf{field[:1].upper() + field[1:]}"
                self.record_call(name, 1, CALL_OVERRIDES[name])
                return ("call", name, [k], CALL_OVERRIDES[name])
            if path.endswith("travelShop") and self.val() == "[":
                self.take("[")
                k = self.expr()
                self.take("]")
                self.record_call("TravelShopItem", 1, CALL_OVERRIDES["TravelShopItem"])
                return ("call", "TravelShopItem", [k], CALL_OVERRIDES["TravelShopItem"])
            if self.val() == "(" :
                raise Unsupported(f"call form {path}")
            name = atom_name(path)
            ty = atom_kind(name, path)
            self.atoms[name] = ty
            self.atom_src[name] = cs_path(path)
            return ("atom", name, ty)
        raise Unsupported(f"unexpected token {v!r}")


#
# Typing. Every value carries its C# type (int, long, bool, float, double). Atoms and calls take the type that pristine
# declares for the member (a field or property `TYPE NAME` or a method `TYPE NAME(`), looked up in a declaration index
# over the whole pristine tree, preferring the file of the owning class (`Main.x` in Main.cs, `Main.player.x` in
# Player.cs). A member whose type is not unique is a generator error, and goes in the overrides below.

C_TO_KIND = {"bool": "Bool", "int": "Int", "long": "Long", "float": "Float", "double": "Double"}

FIELD_DECL_RE = re.compile(r"\b(bool|int|long|float|double|short|ushort|Vector2|Point16)\s+([A-Za-z_]\w*)\s*(?=[=;{,]|$|//)")
METHOD_DECL_RE = re.compile(r"\b(bool|int|long|float|double)\s+([A-Za-z_]\w*)\s*\(")


def decl_index():
    fields, methods = {}, {}
    for dp, _dirs, files in os.walk(PRISTINE):
        for f in files:
            if not f.endswith(".cs"):
                continue
            base = f
            with open(os.path.join(dp, f), encoding="utf-8", errors="ignore") as fh:
                for line in fh:
                    for m in FIELD_DECL_RE.finditer(line):
                        fields.setdefault(m.group(2), set()).add((m.group(1), base))
                    for m in METHOD_DECL_RE.finditer(line):
                        methods.setdefault(m.group(2), set()).add((m.group(1), base))
    return fields, methods


_DECLS = None


def decls():
    global _DECLS
    if _DECLS is None:
        _DECLS = decl_index()
    return _DECLS


# Members whose type the index cannot give (a Point16 field, the report's float, a runtime currency id, an int
# property on a struct): the type and the reason.
KIND_OVERRIDES = {
    "CustomCurrencyIdDefenderMedals": "Int",  # `public static int DefenderMedals`, a runtime id
    "BestiaryReportCompletionPercent": "Float",  # BestiaryUnlockProgressReport.CompletionPercent (float)
    "LocalPlayerCenterTileCoordinatesX": "Int",  # Point16.X (short), promoted to int in the shop's compares
    "LocalPlayerCenterTileCoordinatesY": "Int",
    "MaxItems": "Int",  # `public int maxItems` (the chest's field)
}
CALL_OVERRIDES = {
    "InventoryOfStack": "Int",  # `Item.stack`, an int field of the inventory record
    "InventoryOfType": "Int",  # `Item.type`
    "MainPlayerHasItem": "Bool",  # Player.HasItem (bool), the local inventory read
    "BestiaryGirlIsFairyTorchAvailable": "Bool",  # Chest.cs 3547, a private static bool (native in shop.rs)
    "TravelShopItem": "Int",  # `Main.travelShop[k]`, an int array element
}


def owner_file(path):
    """The pristine file of the owner of a dotted path: `Main.x` is Main.cs, the player paths are Player.cs."""
    parts = path.split(".")
    if path.startswith(("Main.player.", "Main.LocalPlayer.", "LocalPlayer.")):
        return "Player.cs"
    if parts[0] == "Main" and len(parts) >= 2:
        return "Main.cs"
    if len(parts) >= 2:
        return parts[0] + ".cs"
    return None


def kind_of_member(name, hint, table):
    cands = table.get(name, set())
    if hint is not None:
        narrowed = {c for c in cands if c[1] == hint}
        if narrowed:
            cands = narrowed
    kinds = {C_TO_KIND.get(t) for t, _ in cands}
    if len(kinds) != 1 or None in kinds:
        raise Unsupported(f"the C# type of {name} is {sorted(t for t, _ in cands)} in {sorted(f for _, f in cands)[:4]}; add an override")
    return kinds.pop()


def atom_kind(name, path):
    """The kind of a read of `path` (its last member `name`)."""
    if name in KIND_OVERRIDES:
        return KIND_OVERRIDES[name]
    segs = path.split(".")
    if segs[-1] in ("X", "Y") and ("position" in segs or "Center" in segs):
        return "Float"  # Vector2 members (position, Center): float in pristine
    return kind_of_member(segs[-1], owner_file(path), decls()[0])


def call_kind(name, raw):
    """The kind a call returns: `name` is the generated name, `raw` the pristine path (None when it has no owner)."""
    if name in CALL_OVERRIDES:
        return CALL_OVERRIDES[name]
    if raw is None:
        raise Unsupported(f"call {name} has no owner; add an override")
    return kind_of_member(raw.split(".")[-1], owner_file(raw), decls()[1])




def terminates(stmts):
    if not stmts:
        return False
    last = stmts[-1]
    if last[0] in ("break", "return", "continue"):
        return True
    if last[0] == "block":
        return terminates(last[1])
    return False


def method_text(lines, header):
    start = next(i for i, l in enumerate(lines) if l.strip() == header or l.lstrip("\t") == header)
    assert lines[start + 1] == "\t{", lines[start + 1]
    end = next(i for i in range(start + 2, len(lines)) if lines[i] == "\t}")
    return "\n".join(lines[start + 2 : end])


LOCAL_KIND_NAMES = {"int": "Int", "long": "Long", "bool": "Bool", "float": "Float", "double": "Double"}


def build():
    lines = open(CHEST_CS, encoding="utf-8").read().split("\n")
    consts, _sounds, _dups = _gid.load_constants()
    text = method_text(lines, "public void SetupShop(int type)")
    p = Parser(tokenize(text), consts)
    p.locals["type"] = 0
    p.local_types[0] = "int"
    stmts = []
    while p.i < len(p.t):
        s = p.stmt()
        if s is not None:
            stmts.append(s)
    LOCAL_KINDS.clear()
    LOCAL_KINDS.update({slot: LOCAL_KIND_NAMES[ty] for slot, ty in p.local_types.items()})
    return stmts, p


# ---- Rust rendering

BIN_RUST = {
    "+": "Add", "-": "Sub", "*": "Mul", "/": "Div", "%": "Rem",
    "==": "Eq", "!=": "Ne", "<": "Lt", "<=": "Le", ">": "Gt", ">=": "Ge",
    "&": "BitAnd", "|": "BitOr",
}


def rfloat(text):
    if text.endswith("f"):
        return f"{text[:-1]}f32"
    return text


LOCAL_KINDS = {}  # slot -> kind, set by build()
CAST_KINDS = {"long": "Long", "int": "Int", "float": "Float", "double": "Double"}


def promote(a, b):
    """C# binary numeric promotion over kinds: double, then float, then long, then int (equal kinds stay)."""
    if a == b:
        return a
    if "Double" in (a, b):
        return "Double"
    if "Float" in (a, b):
        return "Float"
    if "Long" in (a, b):
        return "Long"
    raise Unsupported(f"no promotion between {a} and {b}")


def skind(e):
    """The C# type of an expression node, from the nodes alone (the interpreter checks the same kinds at run time)."""
    k = e[0]
    if k == "int":
        return "Int"
    if k == "long":
        return "Long"
    if k == "bool":
        return "Bool"
    if k == "float":
        return "Float" if e[1].endswith("f") else "Double"
    if k in ("local", "postinc"):
        return LOCAL_KINDS[e[1]]
    if k == "atom":
        return e[2]
    if k == "call":
        return e[3]
    if k == "buyprice":
        return "Int"
    if k in ("not", "logic"):
        return "Bool"
    if k == "cast":
        return CAST_KINDS[e[1]]
    if k == "bin":
        if e[1] in ("==", "!=", "<", "<=", ">", ">="):
            return "Bool"
        return promote(skind(e[2]), skind(e[3]))
    if k == "cond":
        return promote(skind(e[2]), skind(e[3]))
    raise Unsupported(f"kind of {k}")


def rexpr(e):
    k = e[0]
    if k == "int":
        return f"SExpr::I32({e[1]})"
    if k == "long":
        return f"SExpr::I64({e[1]}i64)"
    if k == "bool":
        return f"SExpr::B({'true' if e[1] else 'false'})"
    if k == "float":
        if e[1].endswith("f"):
            return f"SExpr::F32({rfloat(e[1])})"
        return f"SExpr::F64({e[1]})"
    if k == "local":
        return f"SExpr::L({e[1]})"
    if k == "postinc":
        return f"SExpr::PostInc({e[1]})"
    if k == "atom":
        return f"SExpr::Atom(ShopAtom::{e[1]})"
    if k == "call":
        args = ", ".join(rexpr(a) for a in e[2])
        return f"SExpr::Call(ShopCall::{e[1]}, &[{args}])"
    if k == "buyprice":
        args = ", ".join(rexpr(a) for a in e[1])
        return f"SExpr::BuyPrice(&[{args}])"
    if k == "not":
        return f"SExpr::Not(&{rexpr(e[1])})"
    if k == "cast":
        return f"SExpr::Cast(SKind::{CAST_KINDS[e[1]]}, &{rexpr(e[2])})"
    if k == "bin":
        if e[1] not in BIN_RUST:
            raise Unsupported(f"operator {e[1]}")
        return f"SExpr::Bin(SBin::{BIN_RUST[e[1]]}, &{rexpr(e[2])}, &{rexpr(e[3])})"
    if k == "logic":
        name = "AndAlso" if e[1] == "&&" else "OrElse"
        return f"SExpr::{name}(&{rexpr(e[2])}, &{rexpr(e[3])})"
    if k == "cond":
        # the branch value is converted to the conditional's type (C#), known statically here
        return f"SExpr::Cond(SKind::{skind(e)}, &{rexpr(e[1])}, &{rexpr(e[2])}, &{rexpr(e[3])})"
    raise Unsupported(f"expr {k}")


def rstmts(stmts, ind):
    pad = " " * ind
    out = []
    for s in stmts:
        k = s[0]
        if k == "set":
            ty = {"int": "Int", "long": "Long", "bool": "Bool", "float": "Float", "double": "Double"}[s[3]]
            out.append(f"{pad}SStmt::Set({s[1]}, SKind::{ty}, &{rexpr(s[2])}),")
        elif k == "block":
            out.append(f"{pad}SStmt::Block(&[")
            out += rstmts(s[1], ind + 4)
            out.append(f"{pad}]),")
        elif k == "if":
            out.append(f"{pad}SStmt::If(&{rexpr(s[1])}, &[")
            out += rstmts(s[2], ind + 4)
            out.append(f"{pad}], &[")
            out += rstmts(s[3], ind + 4)
            out.append(f"{pad}]),")
        elif k == "while":
            out.append(f"{pad}SStmt::While(&{rexpr(s[1])}, &[")
            out += rstmts(s[2], ind + 4)
            out.append(f"{pad}]),")
        elif k == "for":
            out.append(f"{pad}SStmt::For(&[")
            out += rstmts([s[1]], ind + 4)
            out.append(f"{pad}], &{rexpr(s[2])}, &[")
            out += rstmts([s[3]], ind + 4)
            out.append(f"{pad}], &[")
            out += rstmts(s[4], ind + 4)
            out.append(f"{pad}]),")
        elif k == "switch":
            out.append(f"{pad}SStmt::Switch(&{rexpr(s[1])}, &[")
            for labels, body in s[2]:
                lab = ", ".join(str(x) for x in labels)
                out.append(f"{pad}    SCase {{ labels: &[{lab}], body: &[")
                out += rstmts(body, ind + 8)
                out.append(f"{pad}    ] }},")
            out.append(f"{pad}], &[")
            out += rstmts(s[3], ind + 4)
            out.append(f"{pad}]),")
        elif k in ("break", "continue", "return"):
            out.append(f"{pad}SStmt::{k.capitalize()},")
        elif k == "clear":
            out.append(f"{pad}SStmt::Clear(&{rexpr(s[1])}),")
        elif k == "stock":
            out.append(f"{pad}SStmt::Stock(&{rexpr(s[1])}, &{rexpr(s[2])}),")
        elif k == "price":
            out.append(f"{pad}SStmt::CustomPrice(&{rexpr(s[1])}, &{rexpr(s[2])}),")
        elif k == "currency":
            out.append(f"{pad}SStmt::SpecialCurrency(&{rexpr(s[1])}, &{rexpr(s[2])}),")
        elif k == "shopflag":
            out.append(f"{pad}SStmt::IsAShopItem(&{rexpr(s[1])}, &{rexpr(s[2])}),")
        elif k == "alias_items":
            continue
        else:
            raise Unsupported(f"stmt {k}")
    return out


def render(stmts, p):
    atoms = sorted(p.atoms.items())
    calls = sorted((n, a, k) for n, (a, k) in p.calls.items())
    lines = [
        "//! GENERATED by tools/gen-shop.py from pristine Chest.cs (`SetupShop(type)`, plans/59 ABI 41). Do not edit.",
        "//!",
        "//! The shop builder as op trees over `shop.rs`'s interpreter. Every read of the player, the world, the NPCs and",
        "//! the bestiary is a `ShopAtom` or a `ShopCall`, implemented by the environment with the kind given by",
        "//! `atom_kind` / `call_kind` (the C# type pristine declares).",
        "",
        "#![allow(clippy::all, non_camel_case_types)]",
        "",
        "/// A C# type of the shop body: bool, int (32-bit), long (64-bit), float (f32) or double (f64).",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
        "pub enum SKind {",
        "    Bool, Int, Long, Float, Double,",
        "}",
        "",
        "/// A read of the world, the player or the NPC state.",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
        "pub enum ShopAtom {",
    ]
    lines += [f"    {n}," for n, _ in atoms]
    lines += [
        "}",
        "",
        "/// The kind of a read (its pristine declaration).",
        "pub fn atom_kind(a: ShopAtom) -> SKind {",
        "    match a {",
    ]
    lines += [f"        ShopAtom::{n} => SKind::{k}," for n, k in atoms]
    lines += [
        "    }",
        "}",
        "",
        "/// A call with int arguments, implemented by the environment (or natively, where the shop runs it).",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
        "pub enum ShopCall {",
    ]
    lines += [f"    {n}, // {a} argument(s)" for n, a, _ in calls]
    lines += [
        "}",
        "",
        "/// The kind a call returns (its pristine declaration).",
        "pub fn call_kind(c: ShopCall) -> SKind {",
        "    match c {",
    ]
    lines += [f"        ShopCall::{n} => SKind::{k}," for n, _, k in calls]
    lines += [
        "    }",
        "}",
        "",
        "/// Binary operators. Arithmetic and comparisons follow C#'s promotion; `Div` and `Rem` refuse zero.",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
        "pub enum SBin {",
        "    Add, Sub, Mul, Div, Rem, Eq, Ne, Lt, Le, Gt, Ge, BitAnd, BitOr,",
        "}",
        "",
        "/// An expression with its C# type (the literal's kind, the atom's or call's kind, the promoted kind of a binary",
        "/// operation). `SExpr::Cast` takes the kind it converts to, `SExpr::Cond` the kind of its result.",
        "#[derive(Clone, Copy, Debug)]",
        "pub enum SExpr {",
        "    I32(i32),",
        "    I64(i64),",
        "    B(bool),",
        "    F32(f32),",
        "    F64(f64),",
        "    L(u8),",
        "    /// `local++` as a value: the old value, the local incremented.",
        "    PostInc(u8),",
        "    Atom(ShopAtom),",
        "    Call(ShopCall, &'static [SExpr]),",
        "    /// `Item.buyPrice(platinum, gold, silver, copper)`: four ints, an int result.",
        "    BuyPrice(&'static [SExpr]),",
        "    Not(&'static SExpr),",
        "    Cast(SKind, &'static SExpr),",
        "    Bin(SBin, &'static SExpr, &'static SExpr),",
        "    AndAlso(&'static SExpr, &'static SExpr),",
        "    OrElse(&'static SExpr, &'static SExpr),",
        "    Cond(SKind, &'static SExpr, &'static SExpr, &'static SExpr),",
        "}",
        "",
        "/// A case of a switch (no fallthrough).",
        "#[derive(Clone, Copy, Debug)]",
        "pub struct SCase {",
        "    pub labels: &'static [i64],",
        "    pub body: &'static [SStmt],",
        "}",
        "",
        "/// A statement. The shop rows: `Stock` is `array[i].SetDefaults(t)`, `Clear` is `array[i] = new Item()`,",
        "/// `CustomPrice` and `SpecialCurrency` are the two fields outside the record.",
        "#[derive(Clone, Copy, Debug)]",
        "pub enum SStmt {",
        "    /// A local of the given kind is assigned (C# implicit conversion to that kind).",
        "    Set(u8, SKind, &'static SExpr),",
        "    Block(&'static [SStmt]),",
        "    If(&'static SExpr, &'static [SStmt], &'static [SStmt]),",
        "    While(&'static SExpr, &'static [SStmt]),",
        "    For(&'static [SStmt], &'static SExpr, &'static [SStmt], &'static [SStmt]),",
        "    Switch(&'static SExpr, &'static [SCase], &'static [SStmt]),",
        "    Break,",
        "    Continue,",
        "    Return,",
        "    Clear(&'static SExpr),",
        "    Stock(&'static SExpr, &'static SExpr),",
        "    CustomPrice(&'static SExpr, &'static SExpr),",
        "    SpecialCurrency(&'static SExpr, &'static SExpr),",
        "    /// `array[i].isAShopItem = value` (the record's `is_a_shop_item`).",
        "    IsAShopItem(&'static SExpr, &'static SExpr),",
        "}",
        "",
        "/// `Chest.SetupShop(type)`; the local `type` is slot 0.",
        "pub static SETUP_SHOP: &[SStmt] = &[",
    ]
    lines += rstmts(stmts, 4)
    lines.append("];")
    lines.append("")
    lines.append("/// Local slots the shop body uses.")
    lines.append(f"pub const SHOP_LOCAL_SLOTS: usize = {max(len(p.locals), 1)};")
    lines.append("")
    lines.append("/// The kind of each local slot (`SHOP_LOCAL_KINDS[slot]`), as declared.")
    lines.append("pub const SHOP_LOCAL_KINDS: &[SKind] = &[")
    lines += [f"    SKind::{LOCAL_KIND_NAMES[p.local_types.get(i, 'int')]}," for i in range(max(len(p.locals), 1))]
    lines.append("];")
    lines.append("")
    return "\n".join(lines)


def pristine_case_labels(path, signatures):
    """Self-test (audit of plan 59, step 0): the `case` labels of the given methods in pristine source, counted with
    nesting. A parsed table that drops a label fails the generator (see main)."""
    lines = open(path, encoding="utf-8-sig").read().split("\n")
    total = 0
    for sig in signatures:
        s = next(i for i, l in enumerate(lines) if re.search(sig, l))
        e = next(i for i in range(s + 1, len(lines)) if lines[i] == "\t}")
        total += sum(1 for l in lines[s:e] if re.match(r"\s*case -?\d+:", l))
    return total


def table_labels(text, kind):
    """Labels in the rendered table (`SCase { labels: &[...] }` or `LCase { ... }`)."""
    n = 0
    for m in re.finditer(kind + r" \{ labels: &\[([^\]]*)\]", text):
        n += len([x for x in m.group(1).split(",") if x.strip()])
    return n


CS_OUT = os.path.join(ROOT, "csharp", "common", "PortDiag", "ShopPack.g.cs")

CS_KIND_EXPR = {
    "Bool": "(({e}) ? 1L : 0L)",
    "Int": "(long)({e})",
    "Long": "(long)({e})",
    "Float": "(long)(uint)BitConverter.SingleToInt32Bits((float)({e}))",
    "Double": "BitConverter.DoubleToInt64Bits((double)({e}))",
}

# The packers that are not atoms (NPC presence, inventory presence, town NPCs, bestiary, Main.travelShop). They are
# fixed C# text here, so the generator's output is the whole ShopPack.g.cs.
CS_PACKERS = """\
	/// `NPC.AnyNPCs(t)` for every type t below `count` (the shop's NPC presence). One byte each.
	internal static byte[] NpcActive(int count)
	{
		var r = new byte[count];
		for (int t = 0; t < count; t++) r[t] = (byte)(NPC.AnyNPCs(t) ? 1 : 0);
		return r;
	}

	/// `Main.LocalPlayer.HasItemInAnyInventory(t)` for every item id below `count`.
	internal static byte[] AnyInventory(int count)
	{
		var r = new byte[count];
		Player lp = Main.LocalPlayer;
		for (int t = 0; t < count; t++) r[t] = (byte)(lp.HasItemInAnyInventory(t) ? 1 : 0);
		return r;
	}

	/// The town NPCs of TeleportPylonsSystem.DoesPositionHaveEnoughNPCs: active, isLikeATownNPC and not homeless (the
	/// rectangle and distance tests are the native side's). Cx and Cy are Center / 16f.
	internal static NativeTownNpc[] TownNpcs()
	{
		var list = new List<NativeTownNpc>();
		for (int i = 0; i < Main.maxNPCs; i++)
		{
			NPC n = Main.npc[i];
			if (!n.active || !n.isLikeATownNPC || n.homeless) continue;
			list.Add(new NativeTownNpc { HomeX = n.homeTileX, HomeY = n.homeTileY, Cx = n.Center.X / 16f, Cy = n.Center.Y / 16f });
		}
		return list.ToArray();
	}

	/// The Main.travelShop slots (TravelShopMaxSlots long).
	internal static int[] Travel()
	{
		var r = new int[Main.travelShop.Length];
		Array.Copy(Main.travelShop, r, r.Length);
		return r;
	}

	/// The unlock states of BestiaryGirl_IsFairyTorchAvailable's entries (585, 584, 583): the enum's value, or 255 when
	/// the registry has no entry for the id (the native side refuses that run).
	internal static byte[] Bestiary()
	{
		int[] ids = { 585, 584, 583 };
		var r = new byte[ids.Length];
		for (int k = 0; k < ids.Length; k++)
		{
			var entry = Main.BestiaryDB.FindEntryByNPCID(ids[k]);
			r[k] = entry == null ? (byte)255 : (byte)(int)entry.UIInfoProvider.GetEntryUICollectionInfo().UnlockState;
		}
		return r;
	}
"""


def render_cs(p):
    """ShopPack.g.cs: every atom evaluated from its pristine path, in ShopAtom order, and the fixed packers."""
    atoms = sorted(p.atoms.items())
    lines = [
        "// GENERATED by tools/gen-shop.py from pristine Chest.cs (plans/59 ABI 41: SetupShop's reads). Do not edit.",
        "// Each atom is read from the path pristine uses, in the enum order of rust item/shop_table.rs (ShopAtom); the",
        "// startup check (ShopBridge) compares these names with trs_shop_atom_name.",
        "using System;",
        "using System.Collections.Generic;",
        "using Microsoft.Xna.Framework;",
        "using Terraria.DataStructures;",
        "using Terraria.GameContent;",
        "using Terraria.GameContent.Bestiary;",
        "using Terraria.GameContent.Events;",
        "using Terraria.ID;",
        "",
        "namespace Terraria.PortDiag;",
        "",
        "internal static class ShopPack",
        "{",
        "\t/// Atom names in ShopAtom order.",
        "\tinternal static readonly string[] AtomNames = {",
    ]
    lines += [f'\t\t"{n}",' for n, _ in atoms]
    lines += [
        "\t};",
        "",
        "\t/// Reads every atom into dst[index] (index = ShopAtom position; bool 0/1, int and long as is, float and double",
        "\t/// as their bits). `maxItems` is the chest's field.",
        "\tinternal static void Atoms(int maxItems, long[] dst)",
        "\t{",
    ]
    for i, (n, kind) in enumerate(atoms):
        src = p.atom_src.get(n)
        if src is None:
            raise Unsupported(f"atom {n} has no C# source")
        lines.append(f"\t\tdst[{i}] = " + CS_KIND_EXPR[kind].format(e=src) + ";")
    lines += ["\t}", ""]
    return "\n".join(lines) + "\n" + CS_PACKERS + "}\n"


def render_names(p):
    """The Rust table of atom names (the same order as the enum), for the startup check."""
    atoms = sorted(p.atoms.items())
    lines = ["", "/// The names of the atoms in enum order (checked against ShopPack.AtomNames at startup).",
             f"pub const ATOM_NAMES: [&str; {len(atoms)}] = ["]
    lines += [f'    "{n}",' for n, _ in atoms]
    lines += ["];", ""]
    return "\n".join(lines)


def main():
    check = "--check" in sys.argv
    stmts, p = build()
    print(f"statements: {len(stmts)}; atoms: {len(p.atoms)}; calls: {len(p.calls)}; locals: {len(p.locals)}")
    text = render(stmts, p) + render_names(p)
    cs_text = render_cs(p)
    want = pristine_case_labels(CHEST_CS, ['public void SetupShop\\(int type\\)'])
    have = table_labels(text, "SCase")
    if have != want:
        raise SystemExit(f"gen-shop: {have} case labels in the table, {want} in pristine (a label was dropped)")
    print(f"case labels: {have} in the table, {want} in pristine")
    if check:
        cur = open(OUT, encoding="utf-8").read() if os.path.exists(OUT) else ""
        cur_cs = open(CS_OUT, encoding="utf-8").read() if os.path.exists(CS_OUT) else ""
        if cur != text or cur_cs != cs_text:
            print(f"{OUT if cur != text else CS_OUT} would change", file=sys.stderr)
            sys.exit(1)
        print("shop table is current; ShopPack.g.cs is current")
        return
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(text)
    with open(CS_OUT, "w", encoding="utf-8") as f:
        f.write(cs_text)
    print("wrote", OUT, CS_OUT)


if __name__ == "__main__":
    try:
        main()
    except Unsupported as e:
        print("gen-shop: unsupported:", e, file=sys.stderr)
        sys.exit(2)
