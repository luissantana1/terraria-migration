#!/usr/bin/env python3
"""GENERATED-SOURCE TOOL (plans/59 ABI 39 unit 52): the loot bag and crate bodies as data.

Reads pristine Player.cs (read only) and emits rust/crates/terraria_rs/src/item/loot_table.rs with three op trees:
  OPEN_BOSS_BAG          Player.OpenBossBag(type), up to the NPC coin tail (the tail is native, in loot.rs)
  OPEN_FISHING_CRATE     Player.OpenFishingCrate(crateItemID), whole body
  TRY_GETTING_DEV_ARMOR  Player.TryGettingDevArmor(source), whole body

The bodies are switches of Main.rand draws and QuickSpawnItem calls; no drop database is read (checked: 0 references).
Any construct this parser does not know is an error (no silent Raw rows). Floats are refused: the coin tail is the only
float code and it is written by hand.

Usage: gen-loot.py [--check]
"""
import importlib.util
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PRISTINE = os.path.join(
    os.path.dirname(ROOT), "terraria-reference", "decompiled-pristine", "Terraria"
)
PLAYER_CS = os.path.join(PRISTINE, "Player.cs")
OUT = os.path.join(ROOT, "rust", "crates", "terraria_rs", "src", "item", "loot_table.rs")

_spec = importlib.util.spec_from_file_location("gen_item_defaults", os.path.join(ROOT, "tools", "gen-item-defaults.py"))
_gid = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_gid)


class Unsupported(Exception):
    pass


METHODS = {
    "OpenBossBag": ("public void OpenBossBag(int type)", "boss", True),
    "OpenFishingCrate": ("public void OpenFishingCrate(int crateItemID)", "crate", False),
    "TryGettingDevArmor": ("private void TryGettingDevArmor(IEntitySource source)", "devarmor", False),
}

FLAGS = {
    "Main.masterMode": "MasterMode",
    "WorldGen.crimson": "Crimson",
    "extraAccessory": "ExtraAccessory",
    "Main.remixWorld": "RemixWorld",
    "Main.tenthAnniversaryWorld": "TenthAnniversary",
    "WorldGen.Skyblock.lowTiles": "SkyblockLowTiles",
}

TOKEN_RE = re.compile(
    r"\s*(?:"
    r"(\d+\.\d*f?|\d+f|\d+\.\d+)"  # float (refused)
    r"|(\d+)"
    r"|([A-Za-z_][A-Za-z_0-9]*(?:\.[A-Za-z_][A-Za-z_0-9]*)*)"
    r"|(=>|==|!=|<=|>=|&&|\|\||<<|>>|\+=|-=|\*=|/=|\+\+|--|[-+*/%<>=!&|^?:;,(){}\[\]])"
    r")"
)


def tokenize(text):
    text = re.sub(r"//[^\n]*", "", text)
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
            raise Unsupported(f"float literal {m.group(1)}")
        elif m.group(2):
            out.append(("int", int(m.group(2))))
        elif m.group(3):
            out.append(("id", m.group(3)))
        else:
            out.append(("op", m.group(4)))
    return out


def terminates(stmts):
    """A statement list that ends in a jump (directly or in a trailing block): no fallthrough."""
    if not stmts:
        return False
    last = stmts[-1]
    if last[0] in ("break", "return", "continue"):
        return True
    if last[0] == "block":
        return terminates(last[1])
    return False


class Parser:
    def __init__(self, toks, consts):
        self.t = toks
        self.i = 0
        self.consts = consts
        self.locals = {}
        self.lists = {}

    # ---- token helpers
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
        if v == "NPC":
            raise StopIteration
        if v == "IEntitySource":
            # `IEntitySource itemSource_OpenItem = GetItemSource_OpenItem(...)`: the source only; no draws.
            self.take()
            self.take()
            self.take("=")
            self.take()
            self.take("(")
            self.expr_args_skip()
            self.take(";")
            return None
        s = self.simple()
        self.take(";")
        return s

    def body(self):
        if self.val() == "{":
            return self.block()
        s = self.stmt()
        return [] if s is None else [s]

    def expr_args_skip(self):
        # skips the rest of a call argument list whose '(' was consumed; consumes the ')'
        depth = 1
        while depth:
            tok = self.take()
            if tok == "(":
                depth += 1
            elif tok == ")":
                depth -= 1

    def simple(self):
        v = self.val()
        if v in ("int", "short", "bool"):
            self.take()
            name = self.take()
            s = self.slot(name)
            if self.val() == "=":
                self.take("=")
                return ("set", s, self.expr())
            return ("set", s, ("int", 0))
        if v == "List":
            self.take("List")
            self.take("<")
            self.take("int")
            self.take(">")
            name = self.take()
            self.take("=")
            self.take("new")
            self.take("List")
            self.take("<")
            self.take("int")
            self.take(">")
            self.take("{")
            vals = []
            while self.val() != "}":
                vals.append(self.const_value(self.take()))
                if self.val() == ",":
                    self.take(",")
            self.take("}")
            if name in self.locals:
                raise Unsupported(f"list {name} redeclared")
            self.lists[name] = len(self.lists)
            return ("listinit", self.lists[name], vals)
        if v in ("float", "double"):
            raise Unsupported("float local")
        if v in ("QuickSpawnItem",):
            return self.call_stmt()
        if v == "TryGettingDevArmor":
            self.take()
            self.take("(")
            self.take()  # source
            self.take(")")
            return ("devarmor",)
        kind, name = self.peek()
        if kind == "id" and "." in name and name.endswith(".RemoveAt"):
            base = name[: -len(".RemoveAt")]
            self.take()
            self.take("(")
            idx = self.expr()
            self.take(")")
            if base not in self.lists:
                raise Unsupported(f"RemoveAt on {base}")
            return ("listremove", self.lists[base], idx)
        if kind == "id" and self.peek(1)[1] in ("++", "--"):
            self.take()
            op = self.take()
            s = self.slot(name)
            return ("set", s, ("bin", "+" if op == "++" else "-", ("local", s), ("int", 1)))
        if kind == "id" and self.peek(1)[1] in ("=", "+=", "-=", "*=", "/="):
            self.take()
            op = self.take()
            s = self.slot(name) if name in self.locals else None
            if s is None:
                raise Unsupported(f"assignment to unknown local {name}")
            rhs = self.expr()
            if op == "=":
                return ("set", s, rhs)
            return ("set", s, ("bin", op[0], ("local", s), rhs))
        raise Unsupported(f"unknown statement starting {v!r}")

    def call_stmt(self):
        name = self.take()
        self.take("(")
        src = self.take()
        if src != "itemSource_OpenItem" and src != "source":
            raise Unsupported(f"QuickSpawnItem source {src}")
        self.take(",")
        item = self.expr()
        stack = None
        if self.val() == ",":
            self.take(",")
            stack = self.expr()
        self.take(")")
        return ("spawn", item, stack)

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

    # ---- expressions (C# precedence)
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
        if v == "(" and self.peek(1)[0] == "id" and self.peek(1)[1] in ("short", "int") and self.peek(2)[1] == ")":
            self.take("(")
            self.take()
            self.take(")")
            return self.unary()  # casts between int-sized types are identities here
        return self.postfix()

    def take_int(self):
        kind, v = self.peek()
        if kind != "int":
            raise Unsupported("expected an integer literal")
        self.take()
        return v

    def postfix(self):
        p = self.primary()
        if self.val() == "switch" and self.peek(1)[1] == "{":
            # C# switch expression: subject switch { N => e, ..., _ => e, }
            self.take("switch")
            self.take("{")
            arms = []
            default = None
            while self.val() != "}":
                tok = self.take()
                self.take("=>")
                value = self.expr()
                if tok == "_":
                    default = value
                else:
                    arms.append((self.const_value(tok), value))
                if self.val() == ",":
                    self.take(",")
            self.take("}")
            if default is None:
                raise Unsupported("switch expression without a default arm")
            return ("match", p, arms, default)
        if self.val() == "[":
            self.take("[")
            idx = self.expr()
            self.take("]")
            if p[0] == "setlookup":
                return ("setlookup", p[1], idx)
            raise Unsupported("index on non-set")
        return p

    def primary(self):
        kind, v = self.peek()
        if kind == "int":
            self.take()
            return ("int", v)
        if v == "(":
            self.take("(")
            e = self.expr()
            self.take(")")
            return e
        if v in ("true", "false"):
            self.take()
            return ("int", 1 if v == "true" else 0)
        if kind == "id":
            if v == "Main.rand.Next":
                self.take()
                self.take("(")
                if self.val() == ")":
                    raise Unsupported("Next()")
                a = self.expr()
                if self.val() == ",":
                    self.take(",")
                    b = self.expr()
                    self.take(")")
                    return ("nextrange", a, b)
                self.take(")")
                return ("next", a)
            if v == "Utils.SelectRandom":
                self.take()
                self.take("(")
                if self.take() != "Main.rand":
                    raise Unsupported("SelectRandom rng")
                self.take(",")
                self.take("new")
                self.take("short")
                self.take("[")
                n = self.take()
                self.take("]")
                self.take("{")
                vals = []
                while self.val() != "}":
                    vals.append(self.const_value(self.take()))
                    if self.val() == ",":
                        self.take(",")
                self.take("}")
                self.take(")")
                if int(n) != len(vals):
                    raise Unsupported("SelectRandom length")
                return ("select", vals)
            if v == "HasItem":
                self.take()
                self.take("(")
                a = self.expr()
                self.take(")")
                return ("has", a)
            if v in FLAGS:
                self.take()
                return ("flag", FLAGS[v])
            if v == "extraAccessory":
                self.take()
                return ("flag", "ExtraAccessory")
            if v == "type" or v == "crateItemID":
                self.take()
                return ("local", 0)
            if v.startswith("ItemID.Sets.") and v.count(".") == 2:
                self.take()
                return ("setlookup", v[len("ItemID.Sets."):], None)
            if v.startswith("ItemID."):
                self.take()
                return ("int", self.const_value(v))
            if v.endswith(".Count") and v[: -len(".Count")] in self.lists:
                self.take()
                return ("listcount", self.lists[v[: -len(".Count")]])
            if v in self.locals:
                self.take()
                return ("local", self.locals[v])
            if v in self.lists:
                self.take()
                self.take("[")
                idx = self.expr()
                self.take("]")
                return ("listat", self.lists[v], idx)
            raise Unsupported(f"unknown identifier {v}")
        raise Unsupported(f"unexpected token {v!r}")


def method_text(lines, header):
    start = next(i for i, l in enumerate(lines) if l.strip() == header or l.lstrip("\t") == header)
    assert lines[start + 1] == "\t{", lines[start + 1]
    end = next(i for i in range(start + 2, len(lines)) if lines[i] == "\t}")
    return "\n".join(lines[start + 2 : end])


def parse_method(lines, header, consts, stop_at_npc):
    text = method_text(lines, header)
    if stop_at_npc:
        cut = text.find("NPC nPC = new NPC();")
        if cut < 0:
            raise Unsupported("no NPC tail marker")
        text = text[:cut]
    p = Parser(tokenize(text), consts)
    out = []
    p.locals["type"] = 0  # the parameter's slot (boss bag and crate, the first local)
    if header.endswith("(int type)"):
        p.locals = {"type": 0}
    elif header.endswith("(int crateItemID)"):
        p.locals = {"crateItemID": 0}
    else:
        p.locals = {}
    try:
        while p.i < len(p.t):
            s = p.stmt()
            if s is not None:
                out.append(s)
    except StopIteration:
        if not stop_at_npc:
            raise Unsupported("NPC tail in a body that should be whole")
    return out, p


# ---- Rust rendering

BIN_RUST = {
    "+": "Add", "-": "Sub", "*": "Mul", "/": "Div", "%": "Rem",
    "==": "Eq", "!=": "Ne", "<": "Lt", "<=": "Le", ">": "Gt", ">=": "Ge",
    "&": "BitAnd", "|": "BitOr",
}


def rexpr(e):
    k = e[0]
    if k == "int":
        return f"LExpr::I({e[1]})"
    if k == "local":
        return f"LExpr::L({e[1]})"
    if k == "flag":
        return f"LExpr::Flag(LFlag::{e[1]})"
    if k == "next":
        return f"LExpr::Next(&{rexpr(e[1])})"
    if k == "nextrange":
        return f"LExpr::NextRange(&{rexpr(e[1])}, &{rexpr(e[2])})"
    if k == "not":
        return f"LExpr::Not(&{rexpr(e[1])})"
    if k == "bin":
        if e[1] not in BIN_RUST:
            raise Unsupported(f"operator {e[1]}")
        return f"LExpr::Bin(LBin::{BIN_RUST[e[1]]}, &{rexpr(e[2])}, &{rexpr(e[3])})"
    if k == "logic":
        name = "AndAlso" if e[1] == "&&" else "OrElse"
        return f"LExpr::{name}(&{rexpr(e[2])}, &{rexpr(e[3])})"
    if k == "cond":
        return f"LExpr::Cond(&{rexpr(e[1])}, &{rexpr(e[2])}, &{rexpr(e[3])})"
    if k == "has":
        return f"LExpr::Has(&{rexpr(e[1])})"
    if k == "select":
        vals = ", ".join(str(v) for v in e[1])
        return f"LExpr::Select(&[{vals}])"
    if k == "setlookup":
        return f"LExpr::InSet(&crate::item::id_sets::{_gid.rust_set_name(e[1])}, &{rexpr(e[2])})"
    if k == "listcount":
        return f"LExpr::ListCount({e[1]})"
    if k == "match":
        arms = ", ".join(f"({v}, &{rexpr(e)})" for v, e in e[2])
        return f"LExpr::Match(&{rexpr(e[1])}, &[{arms}], &{rexpr(e[3])})"
    if k == "listat":
        return f"LExpr::ListAt({e[1]}, &{rexpr(e[2])})"
    raise Unsupported(f"expr {k}")


def rstmts(stmts, ind):
    pad = " " * ind
    out = []
    for s in stmts:
        k = s[0]
        if k == "set":
            out.append(f"{pad}LStmt::Set({s[1]}, &{rexpr(s[2])}),")
        elif k == "block":
            out.append(f"{pad}LStmt::Block(&[")
            out += rstmts(s[1], ind + 4)
            out.append(f"{pad}]),")
        elif k == "if":
            out.append(f"{pad}LStmt::If(&{rexpr(s[1])}, &[")
            out += rstmts(s[2], ind + 4)
            out.append(f"{pad}], &[")
            out += rstmts(s[3], ind + 4)
            out.append(f"{pad}]),")
        elif k == "while":
            out.append(f"{pad}LStmt::While(&{rexpr(s[1])}, &[")
            out += rstmts(s[2], ind + 4)
            out.append(f"{pad}]),")
        elif k == "for":
            out.append(f"{pad}LStmt::For(&[")
            out += rstmts([s[1]], ind + 4)
            out.append(f"{pad}], &{rexpr(s[2])}, &[")
            out += rstmts([s[3]], ind + 4)
            out.append(f"{pad}], &[")
            out += rstmts(s[4], ind + 4)
            out.append(f"{pad}]),")
        elif k == "switch":
            out.append(f"{pad}LStmt::Switch(&{rexpr(s[1])}, &[")
            for labels, body in s[2]:
                lab = ", ".join(str(x) for x in labels)
                out.append(f"{pad}    LCase {{ labels: &[{lab}], body: &[")
                out += rstmts(body, ind + 8)
                out.append(f"{pad}    ] }},")
            out.append(f"{pad}], &[")
            out += rstmts(s[3], ind + 4)
            out.append(f"{pad}]),")
        elif k in ("break", "continue", "return"):
            out.append(f"{pad}LStmt::{k.capitalize()},")
        elif k == "spawn":
            stack = "None" if s[2] is None else f"Some(&{rexpr(s[2])})"
            out.append(f"{pad}LStmt::Spawn(&{rexpr(s[1])}, {stack}),")
        elif k == "devarmor":
            out.append(f"{pad}LStmt::TryGettingDevArmor,")
        elif k == "listinit":
            vals = ", ".join(str(v) for v in s[2])
            out.append(f"{pad}LStmt::ListInit({s[1]}, &[{vals}]),")
        elif k == "listremove":
            out.append(f"{pad}LStmt::ListRemoveAt({s[1]}, &{rexpr(s[2])}),")
        else:
            raise Unsupported(f"stmt {k}")
    return out


def render(bodies):
    lines = [
        "//! GENERATED by tools/gen-loot.py from pristine Player.cs (plans/59 ABI 39 unit 52). Do not edit.",
        "//!",
        "//! The loot bag and crate bodies as op trees over `loot.rs`'s interpreter: Main.rand draws, QuickSpawnItem calls",
        "//! and the flags, in pristine's order. `OPEN_BOSS_BAG` stops before the NPC coin tail, which `loot.rs` writes.",
        "",
        "#![allow(clippy::all)]",
        "",
        "use crate::item::id_sets::IdSet;",
        "",
        "/// A pristine flag read from the world or the player.",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
        "pub enum LFlag {",
        "    MasterMode,",
        "    Crimson,",
        "    ExtraAccessory,",
        "    RemixWorld,",
        "    TenthAnniversary,",
        "    SkyblockLowTiles,",
        "}",
        "",
        "/// Binary operators (both operands are evaluated; `&&` and `||` are `LExpr::AndAlso` / `OrElse`).",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
        "pub enum LBin {",
        "    Add, Sub, Mul, Div, Rem, Eq, Ne, Lt, Le, Gt, Ge, BitAnd, BitOr,",
        "}",
        "",
        "/// An expression. Integers and bools (0 or 1). `Next` is `Main.rand.Next(max)`; `Select` is",
        "/// `Utils.SelectRandom(Main.rand, values)`, one draw of `Next(len)`.",
        "#[derive(Clone, Copy, Debug)]",
        "pub enum LExpr {",
        "    I(i32),",
        "    L(u8),",
        "    Flag(LFlag),",
        "    Next(&'static LExpr),",
        "    NextRange(&'static LExpr, &'static LExpr),",
        "    Not(&'static LExpr),",
        "    Bin(LBin, &'static LExpr, &'static LExpr),",
        "    AndAlso(&'static LExpr, &'static LExpr),",
        "    OrElse(&'static LExpr, &'static LExpr),",
        "    Cond(&'static LExpr, &'static LExpr, &'static LExpr),",
        "    /// `HasItem(type)` on the player's inventory.",
        "    Has(&'static LExpr),",
        "    Select(&'static [i32]),",
        "    /// `ItemID.Sets.X[id]` as an int (0 or 1 for the bool sets).",
        "    InSet(&'static IdSet, &'static LExpr),",
        "    ListCount(u8),",
        "    /// `list[index]` for a local list.",
        "    ListAt(u8, &'static LExpr),",
        "    /// `subject switch { label => value, ..., _ => default }`: the subject is evaluated once.",
        "    Match(&'static LExpr, &'static [(i32, &'static LExpr)], &'static LExpr),",
        "}",
        "",
        "/// A case of a switch: its labels and its body (no fallthrough; a `break` ends the switch).",
        "#[derive(Clone, Copy, Debug)]",
        "pub struct LCase {",
        "    pub labels: &'static [i32],",
        "    pub body: &'static [LStmt],",
        "}",
        "",
        "/// A statement. `Spawn` is `QuickSpawnItem(source, item[, stack])`; `TryGettingDevArmor` is that method.",
        "#[derive(Clone, Copy, Debug)]",
        "pub enum LStmt {",
        "    Set(u8, &'static LExpr),",
        "    Block(&'static [LStmt]),",
        "    If(&'static LExpr, &'static [LStmt], &'static [LStmt]),",
        "    While(&'static LExpr, &'static [LStmt]),",
        "    For(&'static [LStmt], &'static LExpr, &'static [LStmt], &'static [LStmt]),",
        "    Switch(&'static LExpr, &'static [LCase], &'static [LStmt]),",
        "    Break,",
        "    Continue,",
        "    Return,",
        "    Spawn(&'static LExpr, Option<&'static LExpr>),",
        "    TryGettingDevArmor,",
        "    ListInit(u8, &'static [i32]),",
        "    ListRemoveAt(u8, &'static LExpr),",
        "}",
        "",
    ]
    for name, (stmts, slots, doc) in bodies.items():
        lines.append(f"/// {doc}")
        lines.append(f"pub static {name}: &[LStmt] = &[")
        lines += rstmts(stmts, 4)
        lines.append("];")
        lines.append("")
    locals_n = max(m["locals"] for _, m, _ in bodies.values())
    lists_n = max(m["lists"] for _, m, _ in bodies.values())
    lines.append("/// Local slots any body uses (the interpreter's frame size).")
    lines.append(f"pub const LOOT_LOCAL_SLOTS: usize = {locals_n};")
    lines.append("/// Local lists any body uses.")
    lines.append(f"pub const LOOT_LIST_SLOTS: usize = {max(lists_n, 1)};")
    lines.append("/// The slot of `num10` in OPEN_BOSS_BAG (the coin tail reads it).")
    lines.append(f"pub const BOSS_BAG_NUM10_SLOT: u8 = {bodies['OPEN_BOSS_BAG'][1]['num10']};")
    lines.append("")
    return "\n".join(lines)


def build():
    lines = open(PLAYER_CS, encoding="utf-8").read().split("\n")
    consts, _sounds, _dups = _gid.load_constants()
    bodies = {}
    for key, name, stop in (
        ("OPEN_BOSS_BAG", "OpenBossBag", True),
        ("OPEN_FISHING_CRATE", "OpenFishingCrate", False),
        ("TRY_GETTING_DEV_ARMOR", "TryGettingDevArmor", False),
    ):
        stmts, p = parse_method(lines, METHODS[name][0], consts, stop)
        meta = {"locals": len(p.locals), "lists": len(p.lists), "num10": p.locals.get("num10")}
        doc = {
            "OPEN_BOSS_BAG": "Player.OpenBossBag(type): the switch and the num10 table (the coin tail is native).",
            "OPEN_FISHING_CRATE": "Player.OpenFishingCrate(crateItemID): whole body.",
            "TRY_GETTING_DEV_ARMOR": "Player.TryGettingDevArmor(source): whole body.",
        }[key]
        bodies[key] = (stmts, meta, doc)
    return bodies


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


def main():
    check = "--check" in sys.argv
    bodies = build()
    total = {k: len(v[0]) for k, v in bodies.items()}
    print("statements:", total)
    text = render(bodies)
    want = pristine_case_labels(PLAYER_CS, ['void OpenBossBag\\(', 'void OpenFishingCrate\\(', 'void TryGettingDevArmor\\('])
    have = table_labels(text, "LCase")
    if have != want:
        raise SystemExit(f"gen-loot: {have} case labels in the table, {want} in pristine (a label was dropped)")
    print(f"case labels: {have} in the table, {want} in pristine")
    if check:
        cur = open(OUT, encoding="utf-8").read() if os.path.exists(OUT) else ""
        if cur != text:
            print(f"{OUT} would change", file=sys.stderr)
            sys.exit(1)
        print("loot table is current")
        return
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(text)
    print("wrote", OUT)


if __name__ == "__main__":
    try:
        main()
    except Unsupported as e:
        print("gen-loot: unsupported:", e, file=sys.stderr)
        sys.exit(2)
