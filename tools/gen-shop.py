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
    r"|(\d+)[Ll]?"  # int or long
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
            out.append(("int", int(m.group(2))))
        elif m.group(3):
            out.append(("id", m.group(3)))
        else:
            out.append(("op", m.group(4)))
    return out


# Paths that name a player, the local player, the world or the NPC state: their members become ShopAtom variants.
PLAYER_PREFIXES = ("Main.player[Main.myPlayer].", "Main.LocalPlayer.", "localPlayer.")
ALIASES = {"localPlayer": "Main.LocalPlayer"}


def atom_name(path):
    """`Main.hardMode` -> `MainHardMode`; a path under the player becomes `Player...`."""
    p = path
    for pre, rep in (("Main.player[Main.myPlayer].", "PlayerOf."), ("Main.LocalPlayer.", "LocalPlayer."), ("localPlayer.", "LocalPlayer.")):
        if p.startswith(pre):
            p = rep + p[len(pre):]
            break
    parts = re.split(r"[.\[\]]+", p)
    return "".join(x[:1].upper() + x[1:] for x in parts if x)


class Parser:
    def __init__(self, toks, consts):
        self.t = toks
        self.i = 0
        self.consts = consts
        self.locals = {}
        self.atoms = {}  # name -> "int" | "float"
        self.calls = {}  # name -> arity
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
            return ("set", s, ("int", 0) if v in ("int", "long", "bool") else ("float", "0f"), v)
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
        if v == "-" and self.peek(1)[0] == "int":
            self.take("-")
            return ("int", -self.take_int())
        if v == "(" and self.peek(1)[1] in ("long", "int", "float", "double") and self.peek(2)[1] == ")":
            self.take("(")
            kind = self.take()
            self.take(")")
            e = self.unary()
            return ("cast", kind, e)
        return self.postfix()

    def take_int(self):
        kind, v = self.peek()
        if kind != "int":
            raise Unsupported("expected an integer literal")
        self.take()
        return v

    def postfix(self):
        return self.primary()

    def primary(self):
        kind, v = self.peek()
        if kind == "int":
            self.take()
            return ("int", v)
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
            return ("int", 1 if v == "true" else 0)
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
                self.atoms["MaxItems"] = "int"
                return ("atom", "MaxItems", "int")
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
                            self.atoms[f"LocalPlayerCenterTileCoordinates{axis}"] = "int"
                            args.append(("atom", f"LocalPlayerCenterTileCoordinates{axis}", "int"))
                    else:
                        args.append(self.expr())
                    if self.val() == ",":
                        self.take(",")
                self.take(")")
                if v == "Item.buyPrice":
                    return ("buyprice", args)
                name = atom_name(v) if "." in v else v
                self.calls[name] = len(args)
                return ("call", name, args)
            if v == "CustomCurrencyID.DefenderMedals":
                # `public static int DefenderMedals`, assigned when the currency registers: a runtime input, not a constant.
                self.take()
                self.atoms["CustomCurrencyIdDefenderMedals"] = "int"
                return ("atom", "CustomCurrencyIdDefenderMedals", "int")
            if v.startswith("CustomCurrencyID.") or v.startswith("ItemID.") or v.startswith("NPCID.") or v.startswith("TileID."):
                self.take()
                return ("int", self.const_value(v))
            # field and property paths
            path = v
            self.take()
            head = path.split(".", 1)[0]
            if "." in path and head in self.report_names:
                field = path.split(".", 1)[1]
                name = "BestiaryReport" + field[:1].upper() + field[1:]
                ty = "float" if field == "CompletionPercent" else "int"
                self.atoms[name] = ty
                return ("atom", name, ty)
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
                self.calls[name] = 1
                return ("call", name, [k])
            if path.endswith("travelShop") and self.val() == "[":
                self.take("[")
                k = self.expr()
                self.take("]")
                self.calls["TravelShopItem"] = 1
                return ("call", "TravelShopItem", [k])
            if self.val() == "(" :
                raise Unsupported(f"call form {path}")
            name = atom_name(path)
            ty = "int"
            if path in DOUBLE_PATHS:
                ty = "double"
            elif path.endswith("CompletionPercent") or path.endswith(".Y") or path.endswith(".X"):
                ty = "float"
            self.atoms[name] = ty
            return ("atom", name, ty)
        raise Unsupported(f"unexpected token {v!r}")


# Pristine fields of type double (compared with `(double)` casts or double literals).
DOUBLE_PATHS = {"Main.rockLayer", "Main.worldSurface"}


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


def build():
    lines = open(CHEST_CS, encoding="utf-8").read().split("\n")
    consts, _sounds, _dups = _gid.load_constants()
    text = method_text(lines, "public void SetupShop(int type)")
    p = Parser(tokenize(text), consts)
    p.locals["type"] = 0
    stmts = []
    while p.i < len(p.t):
        s = p.stmt()
        if s is not None:
            stmts.append(s)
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


def rexpr(e):
    k = e[0]
    if k == "int":
        return f"SExpr::I({e[1]})"
    if k == "float":
        if e[1].endswith("f"):
            return f"SExpr::F({rfloat(e[1])})"
        return f"SExpr::D({e[1]})"
    if k == "local":
        return f"SExpr::L({e[1]})"
    if k == "postinc":
        return f"SExpr::PostInc({e[1]})"
    if k == "atom":
        if e[2] == "float":
            return f"SExpr::FAtom(ShopAtom::{e[1]})"
        if e[2] == "double":
            return f"SExpr::DAtom(ShopAtom::{e[1]})"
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
        return f"SExpr::Cast(SCast::{ {'long': 'Long', 'int': 'Int', 'float': 'Float', 'double': 'Double'}[e[1]] }, &{rexpr(e[2])})"
    if k == "bin":
        if e[1] not in BIN_RUST:
            raise Unsupported(f"operator {e[1]}")
        return f"SExpr::Bin(SBin::{BIN_RUST[e[1]]}, &{rexpr(e[2])}, &{rexpr(e[3])})"
    if k == "logic":
        name = "AndAlso" if e[1] == "&&" else "OrElse"
        return f"SExpr::{name}(&{rexpr(e[2])}, &{rexpr(e[3])})"
    if k == "cond":
        return f"SExpr::Cond(&{rexpr(e[1])}, &{rexpr(e[2])}, &{rexpr(e[3])})"
    raise Unsupported(f"expr {k}")


def rstmts(stmts, ind):
    pad = " " * ind
    out = []
    for s in stmts:
        k = s[0]
        if k == "set":
            ty = {"int": "Int", "long": "Long", "bool": "Bool", "float": "Float", "double": "Double"}[s[3]]
            out.append(f"{pad}SStmt::Set({s[1]}, SLocalTy::{ty}, &{rexpr(s[2])}),")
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
    calls = sorted(p.calls.items())
    lines = [
        "//! GENERATED by tools/gen-shop.py from pristine Chest.cs (`SetupShop(type)`, plans/59 ABI 41). Do not edit.",
        "//!",
        "//! The shop builder as op trees over `shop.rs`'s interpreter. Every read of the player, the world, the NPCs and",
        "//! the bestiary is a `ShopAtom` (int, bool or float) or a `ShopCall`, implemented by the environment.",
        "",
        "#![allow(clippy::all)]",
        "",
        "/// A read of the world, the player or the NPC state. The value's type is by kind: int and bool (0/1), float (f32)",
        "/// and double (f64), as the table's `Atom`, `FAtom` and `DAtom` nodes read them.",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
        "pub enum ShopAtom {",
    ]
    lines += [f"    {n}," for n, _ in atoms]
    lines += [
        "}",
        "",
        "/// A call with int arguments, implemented by the environment.",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
        "pub enum ShopCall {",
    ]
    lines += [f"    {n}, // {a} argument(s)" for n, a in calls]
    lines += [
        "}",
        "",
        "/// Int arithmetic: 64-bit (the coin total is a `long`); `Div` and `Rem` truncate and refuse zero.",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
        "pub enum SBin {",
        "    Add, Sub, Mul, Div, Rem, Eq, Ne, Lt, Le, Gt, Ge, BitAnd, BitOr,",
        "}",
        "",
        "/// A cast to `long` or `int` (both 64-bit here, as the values fit), `float` (f32) or `double` (f64).",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
        "pub enum SCast {",
        "    Long, Int, Float, Double,",
        "}",
        "",
        "/// An expression. Int-valued expressions are i64; `F` and `FAtom` are f32; `D` and `DAtom` are f64 (C# `double`).",
        "#[derive(Clone, Copy, Debug)]",
        "pub enum SExpr {",
        "    I(i64),",
        "    F(f32),",
        "    L(u8),",
        "    /// `local++` as a value: the old value, the local incremented.",
        "    PostInc(u8),",
        "    Atom(ShopAtom),",
        "    FAtom(ShopAtom),",
        "    D(f64),",
        "    DAtom(ShopAtom),",
        "    Call(ShopCall, &'static [SExpr]),",
        "    /// `Item.buyPrice(platinum, gold, silver, copper)`.",
        "    BuyPrice(&'static [SExpr]),",
        "    Not(&'static SExpr),",
        "    Cast(SCast, &'static SExpr),",
        "    Bin(SBin, &'static SExpr, &'static SExpr),",
        "    AndAlso(&'static SExpr, &'static SExpr),",
        "    OrElse(&'static SExpr, &'static SExpr),",
        "    Cond(&'static SExpr, &'static SExpr, &'static SExpr),",
        "}",
        "",
        "/// A local's declared type: assignments convert to it (C# assignment conversion).",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
        "pub enum SLocalTy {",
        "    Int, Long, Bool, Float, Double,",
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
        "    Set(u8, SLocalTy, &'static SExpr),",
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
    lines.append(f"/// Local slots the shop body uses.")
    lines.append(f"pub const SHOP_LOCAL_SLOTS: usize = {max(len(p.locals), 1)};")
    lines.append("")
    return "\n".join(lines)


def main():
    check = "--check" in sys.argv
    stmts, p = build()
    print(f"statements: {len(stmts)}; atoms: {len(p.atoms)}; calls: {len(p.calls)}; locals: {len(p.locals)}")
    text = render(stmts, p)
    if check:
        cur = open(OUT, encoding="utf-8").read() if os.path.exists(OUT) else ""
        if cur != text:
            print(f"{OUT} would change", file=sys.stderr)
            sys.exit(1)
        print("shop table is current")
        return
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(text)
    print("wrote", OUT)


if __name__ == "__main__":
    try:
        main()
    except Unsupported as e:
        print("gen-shop: unsupported:", e, file=sys.stderr)
        sys.exit(2)
