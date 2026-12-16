#!/usr/bin/env python3
"""Generate rust/crates/trs_world/src/map_tables_gen.rs: the discovered map's colour and option tables (plan 70, 8f3a2).

Source (read only, plain file reads, no game run, no oracle):
  pristine/Terraria/Map/MapHelper.cs   `MapHelper.Initialize` (209-1791) and the static field declarations
  pristine/Terraria/ID/TileID.cs       `TileID.Count`
  pristine/Terraria/ID/WallID.cs       `WallID.Count`

`Initialize` is a straight-line C# program: array stores, `new Color(r, g, b)` literals, row aliases (`Color[] x = array[i]`),
copy loops, the gradient loops (float arithmetic), the option counts (the first transparent entry, at most 13 for a tile and
2 for a wall), and the lookup layout (`tilePosition`, `wallPosition`, ...). The script runs it with a small interpreter for
the C# subset the method uses, with C# semantics:
  - arrays are references (`Color[] a = array[i]` aliases row i); `Color` is a value (a 4-tuple, A = 255 for `new Color(r, g, b)`);
  - `float` is single precision: each operation is rounded to f32 (double rounding is innocuous for one f32 op);
  - `(byte)` of a float truncates toward zero; `int` `/` truncates toward zero;
  - `ushort` values are range checked; a read outside an array is an error (C# would throw).
Anything outside the subset stops the script with the line that failed. The check list below must pass before the file is written.

Inputs taken from outside pristine: the XNA colour statics `Color.Transparent`, `Color.Black`, `Color.Gray` and
`Color.LightGray` (XNA/FNA source is not in this repo; the values are XNA's), and `MapHelper.MultiplyMapColor`, which is
a builtin here (its pristine body is checked to be `color *= multiplier` with the alpha restored; XNA's `Color * float`
truncates each channel). `Lang.BuildMapAtlas()` (the last statement) fills the map legend text cache, not these tables; it is skipped.

    tools/gen-map-tables.py           write the file (byte-equal on rerun)
    tools/gen-map-tables.py --check   exit 1 if the file on disk differs
"""
import hashlib
import re
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
PRISTINE = os.path.join(ROOT, "pristine", "Terraria")
MAPHELPER = os.path.join(PRISTINE, "Map", "MapHelper.cs")
TILEID = os.path.join(PRISTINE, "ID", "TileID.cs")
WALLID = os.path.join(PRISTINE, "ID", "WallID.cs")
OUT = os.path.join(ROOT, "rust", "crates", "trs_world", "src", "map_tables_gen.rs")

XNA_COLORS = {
    "Transparent": (0, 0, 0, 0),
    "Black": (0, 0, 0, 255),
    "Gray": (128, 128, 128, 255),
    "LightGray": (211, 211, 211, 255),
}
STATIC_NAMES = {
    "tileOptionCounts": "int[]", "wallOptionCounts": "int[]", "tileLookup": "ushort[]", "wallLookup": "ushort[]",
    "tilePosition": "ushort", "wallPosition": "ushort", "liquidPosition": "ushort", "skyPosition": "ushort",
    "dirtPosition": "ushort", "rockPosition": "ushort", "hellPosition": "ushort", "colorLookup": "Color[]",
    "snowTypes": "ushort[]", "wallRangeStart": "ushort", "wallRangeEnd": "ushort",
}
# C# statements that are allowed to call a method with no table effect.
SKIPPED_CALLS = {"Lang.BuildMapAtlas"}


class CsError(Exception):
    pass


def f32(x):
    """Round a Python float to the nearest IEEE single."""
    return struct.unpack("<f", struct.pack("<f", x))[0]


class F(float):
    """A C# `float` value. Every arithmetic result is stored through f32()."""


class Arr(list):
    """A C# array. Counts the writes to each element (the tables are written once per index)."""

    def __init__(self, items):
        super().__init__(items)
        self.writes = [0] * len(items)

    def __setitem__(self, i, v):
        if not (0 <= i < len(self)):
            raise CsError(f"index {i} outside an array of {len(self)}")
        if isinstance(v, F):
            raise CsError("a float stored in a table")
        self.writes[i] += 1
        super().__setitem__(i, v)


# ---------------------------------------------------------------- tokenizer and parser

TOKEN = re.compile(
    r"\s+|//[^\n]*|(\d+\.\d+f?|\d+f|\d+)|([A-Za-z_]\w*)|(==|!=|<=|>=|&&|\|\||\+\+|--|\+=|-=|\*=|/=|[-+*/!<>=()\[\]{};,.])"
)
TYPE_NAMES = {"Color", "int", "ushort", "float", "bool", "byte"}
CAST_TYPES = {"float", "int", "byte", "ushort"}
ASSIGN_OPS = {"=", "+=", "-=", "*=", "/="}


def tokenize(src):
    out = []
    pos = 0
    while pos < len(src):
        m = TOKEN.match(src, pos)
        if not m:
            raise CsError(f"untokenizable text at {pos}: {src[pos:pos + 30]!r}")
        pos = m.end()
        if m.group(1):
            out.append(("num", m.group(1)))
        elif m.group(2):
            out.append(("id", m.group(2)))
        elif m.group(3):
            out.append(("op", m.group(3)))
    return out


class Parser:
    def __init__(self, toks):
        self.t = toks
        self.i = 0

    def peek(self, k=0):
        j = self.i + k
        return self.t[j][1] if j < len(self.t) else ""

    def kind(self, k=0):
        j = self.i + k
        return self.t[j][0] if j < len(self.t) else ""

    def eat(self, text):
        if self.peek() == text and self.kind() in ("op", "id"):
            self.i += 1
            return True
        return False

    def expect(self, text):
        if not self.eat(text):
            raise CsError(f"expected {text!r}, found {self.peek()!r} (token {self.i})")

    def ident(self):
        if self.kind() != "id":
            raise CsError(f"expected an identifier, found {self.peek()!r}")
        self.i += 1
        return self.t[self.i - 1][1]

    def block_body_top(self):
        stmts = []
        while self.i < len(self.t):
            stmts.append(self.stmt())
        return stmts

    # statements
    def block_body(self):
        stmts = []
        while not self.eat("}"):
            if self.kind() == "":
                raise CsError("unexpected end of the method body")
            stmts.append(self.stmt())
        return stmts

    def is_decl(self):
        if self.peek() not in TYPE_NAMES or self.kind() != "id":
            return False
        return self.kind(1) == "id" or (self.peek(1) == "[" and self.peek(2) == "]")

    def decl(self):
        t = self.ident()
        while self.peek() == "[":
            self.expect("[")
            self.expect("]")
            t += "[]"
        decls = []
        while True:
            name = self.ident()
            init = None
            if self.eat("="):
                init = self.expr()
            decls.append((name, init))
            if not self.eat(","):
                break
        return ("decl", t, decls)

    def stmt(self):
        if self.eat("{"):
            return ("block", self.block_body())
        if self.eat(";"):
            return ("block", [])
        if self.peek() == "for" and self.kind() == "id":
            self.i += 1
            self.expect("(")
            if self.is_decl():
                init = self.decl()
                self.expect(";")
            elif self.eat(";"):
                init = None
            else:
                init = ("expr", self.expr())
                self.expect(";")
            cond = None if self.peek() == ";" else self.expr()
            self.expect(";")
            steps = []
            while self.peek() != ")":
                steps.append(self.expr())
                if not self.eat(","):
                    break
            self.expect(")")
            return ("for", init, cond, steps, self.stmt())
        if self.peek() == "if" and self.kind() == "id":
            self.i += 1
            self.expect("(")
            cond = self.expr()
            self.expect(")")
            then = self.stmt()
            els = None
            if self.peek() == "else" and self.kind() == "id":
                self.i += 1
                els = self.stmt()
            return ("if", cond, then, els)
        if self.is_decl():
            d = self.decl()
            self.expect(";")
            return d
        e = self.expr()
        self.expect(";")
        return ("expr", e)

    # expressions, lowest precedence first
    def expr(self):
        left = self.cond_or()
        if self.peek() in ASSIGN_OPS and self.kind() == "op":
            op = self.peek()
            self.i += 1
            return ("assign", op, left, self.expr())
        return left

    def binary(self, ops, sub):
        left = sub()
        while self.kind() == "op" and self.peek() in ops:
            op = self.peek()
            self.i += 1
            left = ("bin", op, left, sub())
        return left

    def cond_or(self):
        return self.binary({"||"}, self.cond_and)

    def cond_and(self):
        return self.binary({"&&"}, self.equality)

    def equality(self):
        return self.binary({"==", "!="}, self.relational)

    def relational(self):
        return self.binary({"<", ">", "<=", ">="}, self.additive)

    def additive(self):
        return self.binary({"+", "-"}, self.multiplicative)

    def multiplicative(self):
        return self.binary({"*", "/"}, self.unary)

    def unary(self):
        if self.kind() == "op" and self.peek() == "!":
            self.i += 1
            return ("not", self.unary())
        if self.kind() == "op" and self.peek() == "-":
            self.i += 1
            return ("neg", self.unary())
        if self.peek() == "(" and self.peek(1) in CAST_TYPES and self.peek(2) == ")" and self.kind(1) == "id":
            t = self.peek(1)
            self.i += 3
            return ("cast", t, self.unary())
        return self.postfix()

    def args(self):
        out = []
        self.expect("(")
        while not self.eat(")"):
            out.append(self.expr())
            if not self.eat(","):
                self.expect(")")
                break
        return out

    def postfix(self):
        e = self.primary()
        while True:
            if self.kind() == "op" and self.peek() == "[":
                self.i += 1
                idx = self.expr()
                self.expect("]")
                e = ("index", e, idx)
            elif self.kind() == "op" and self.peek() == ".":
                self.i += 1
                name = self.ident()
                if self.peek() == "(":
                    e = ("call", ("member", e, name), self.args())
                else:
                    e = ("member", e, name)
            elif self.kind() == "op" and self.peek() == "(" and e[0] == "name":
                e = ("call", e, self.args())
            elif self.kind() == "op" and self.peek() in ("++", "--"):
                op = self.peek()
                self.i += 1
                e = ("postinc", op, e)
            else:
                break
        return e

    def primary(self):
        k, text = self.kind(), self.peek()
        if k == "num":
            self.i += 1
            if text.endswith("f"):
                return ("lit", F(f32(float(text[:-1]))))
            if "." in text:
                raise CsError(f"a double literal {text}")
            return ("lit", int(text))
        if k == "op" and text == "(":
            self.i += 1
            e = self.expr()
            self.expect(")")
            return e
        if k == "id" and text == "new":
            self.i += 1
            tname = self.ident()
            if self.peek() == "(":
                return ("new_obj", tname, self.args())
            self.expect("[")
            size = None
            if not self.eat("]"):
                size = self.expr()
                self.expect("]")
            jag = 0
            while self.peek() == "[" and self.peek(1) == "]":
                self.i += 2
                jag += 1
            items = None
            if self.eat("{"):
                items = []
                while not self.eat("}"):
                    items.append(self.expr())
                    if not self.eat(","):
                        self.expect("}")
                        break
            return ("new_arr", tname, size, jag, items)
        if k == "id" and text in ("true", "false"):
            self.i += 1
            return ("lit", text == "true")
        if k == "id":
            self.i += 1
            return ("name", text)
        raise CsError(f"unexpected token {text!r} in an expression")


# ---------------------------------------------------------------- interpreter

def default_of(t):
    if t == "Color":
        return (0, 0, 0, 0)
    if t in ("int", "ushort", "byte"):
        return 0
    if t == "float":
        return F(0.0)
    if t == "bool":
        return False
    return None


def coerce(t, v):
    """Assignment conversion to the C# type `t` (the subset only)."""
    if t == "float":
        if isinstance(v, F):
            return v
        if type(v) is int:
            return F(float(v))
        raise CsError(f"cannot convert {v!r} to float")
    if t in ("int", "ushort", "byte"):
        if type(v) is not int:
            raise CsError(f"cannot convert {v!r} to {t}")
        limit = {"int": (-2**31, 2**31 - 1), "ushort": (0, 65535), "byte": (0, 255)}[t]
        if not (limit[0] <= v <= limit[1]):
            raise CsError(f"{v} out of range for {t}")
        return v
    if t == "Color":
        if not (isinstance(v, tuple) and len(v) == 4):
            raise CsError(f"cannot convert {v!r} to Color")
        return v
    if t.endswith("[]"):
        if v is None or isinstance(v, Arr):
            return v
        raise CsError(f"cannot convert {v!r} to {t}")
    if t == "bool":
        return v
    raise CsError(f"unknown type {t}")


def num_value(v):
    return float(v) if isinstance(v, F) else v


def arith(op, a, b):
    if isinstance(a, F) or isinstance(b, F):
        x, y = float(a), float(b)
        if op == "+":
            r = x + y
        elif op == "-":
            r = x - y
        elif op == "*":
            r = x * y
        elif op == "/":
            if y == 0.0:
                raise CsError("float division by zero (not in the subset)")
            r = x / y
        else:
            raise CsError(f"float operator {op}")
        return F(f32(r))
    if type(a) is not int or type(b) is not int:
        raise CsError(f"integer operator {op} on {a!r}, {b!r}")
    if op == "+":
        return a + b
    if op == "-":
        return a - b
    if op == "*":
        return a * b
    if op == "/":
        if b == 0:
            raise CsError("integer division by zero")
        q = abs(a) // abs(b)
        return q if (a >= 0) == (b >= 0) else -q
    raise CsError(f"integer operator {op}")


def compare(op, a, b):
    if isinstance(a, tuple) or isinstance(b, tuple):
        if op == "==":
            return a == b
        if op == "!=":
            return a != b
        raise CsError("ordering on Color")
    x, y = num_value(a), num_value(b)
    return {"<": x < y, ">": x > y, "<=": x <= y, ">=": x >= y, "==": x == y, "!=": x != y}[op]


class Interp:
    def __init__(self, statics, constants):
        self.frames = [{}]
        self.statics = statics  # name -> [type, value]
        self.constants = constants  # ("TileID", "Count") -> value

    def cell(self, name):
        for fr in reversed(self.frames):
            if name in fr:
                return fr[name]
        if name in self.statics:
            return self.statics[name]
        raise CsError(f"unknown name {name!r}")

    def has_var(self, name):
        return any(name in fr for fr in self.frames) or name in self.statics

    # expressions
    def ev(self, e):
        k = e[0]
        if k == "lit":
            return e[1]
        if k == "name":
            return self.cell(e[1])[1]
        if k == "index":
            arr = self.ev(e[1])
            i = self.ev(e[2])
            if type(i) is not int or not isinstance(arr, list):
                raise CsError("bad index")
            if not (0 <= i < len(arr)):
                raise CsError(f"index {i} outside an array of {len(arr)}")
            return arr[i]
        if k == "member":
            base = e[1]
            if base[0] == "name" and not self.has_var(base[1]):
                key = (base[1], e[2])
                if base[1] == "Color" and e[2] in XNA_COLORS:
                    return XNA_COLORS[e[2]]
                if key in self.constants:
                    return self.constants[key]
                raise CsError(f"unknown constant {base[1]}.{e[2]}")
            v = self.ev(base)
            if e[2] == "Length" and isinstance(v, list):
                return len(v)
            if isinstance(v, tuple) and e[2] in ("R", "G", "B", "A"):
                return v["RGBA".index(e[2])]
            raise CsError(f"member {e[2]} on {v!r}")
        if k == "call":
            return self.call(e)
        if k == "new_obj":
            if e[1] != "Color" or len(e[2]) != 3:
                raise CsError(f"new {e[1]} with {len(e[2])} arguments is not in the subset")
            rgb = [self.ev(a) for a in e[2]]
            for c in rgb:
                if type(c) is not int or not (0 <= c <= 255):
                    raise CsError(f"Color channel {c!r}")
            return (rgb[0], rgb[1], rgb[2], 255)
        if k == "new_arr":
            _, tname, size, jag, items = e
            if items is not None:
                vals = [coerce(tname if jag == 0 else tname + "[]", self.ev(x)) for x in items]
                if size is not None and self.ev(size) != len(vals):
                    raise CsError("initializer length differs from the size")
                arr = Arr(vals)
                return arr
            n = self.ev(size)
            if type(n) is not int or n < 0:
                raise CsError(f"array size {n!r}")
            if jag:
                return Arr([None] * n)
            return Arr([default_of(tname)] * n)
        if k == "cast":
            v = self.ev(e[2])
            t = e[1]
            if t == "float":
                return coerce("float", v)
            if t == "int":
                return int(v) if isinstance(v, F) else coerce("int", v)
            if t == "byte":
                iv = int(v) if isinstance(v, F) else v
                return coerce("byte", iv)
            if t == "ushort":
                iv = int(v) if isinstance(v, F) else v
                return coerce("ushort", iv)
            raise CsError(f"cast {t}")
        if k == "bin":
            op = e[1]
            if op == "&&":
                return bool(self.ev(e[2])) and bool(self.ev(e[3]))
            if op == "||":
                return bool(self.ev(e[2])) or bool(self.ev(e[3]))
            a = self.ev(e[2])
            b = self.ev(e[3])
            if op in ("==", "!=", "<", ">", "<=", ">="):
                return compare(op, a, b)
            return arith(op, a, b)
        if k == "not":
            return not self.ev(e[1])
        if k == "neg":
            v = self.ev(e[1])
            return F(-float(v)) if isinstance(v, F) else -v
        if k == "assign":
            op, target, rhs = e[1], e[2], e[3]
            if target == ("name", "_"):
                return self.ev(rhs)
            value = self.ev(rhs)
            if op != "=":
                old = self.ev(target)
                value = arith(op[0], old, value)
            return self.store(target, value)
        if k == "postinc":
            target = e[2]
            old = self.ev(target)
            self.store(target, arith("+" if e[1] == "++" else "-", old, 1))
            return old
        raise CsError(f"expression {k} is not in the subset")

    def store(self, target, value):
        if target[0] == "name":
            cell = self.cell(target[1])
            cell[1] = coerce(cell[0], value)
            return cell[1]
        if target[0] == "index":
            arr = self.ev(target[1])
            i = self.ev(target[2])
            if not isinstance(arr, Arr) or type(i) is not int:
                raise CsError("index store on something that is not an array")
            arr[i] = value
            return value
        raise CsError(f"assignment to {target[0]} is not in the subset")

    def call(self, e):
        callee = e[1]
        args = e[2]
        if callee == ("name", "MultiplyMapColor"):
            if len(args) != 2:
                raise CsError("MultiplyMapColor takes two arguments")
            color = self.ev(args[0])
            mult = self.ev(args[1])
            if not isinstance(color, tuple) or not isinstance(mult, F):
                raise CsError("MultiplyMapColor argument types")
            out = []
            for c in range(3):
                v = int(f32(float(color[c]) * float(mult)))
                if not (0 <= v <= 255):
                    raise CsError(f"MultiplyMapColor channel {v} out of range")
                out.append(v)
            return (out[0], out[1], out[2], color[3])
        if callee[0] == "member" and callee[1][0] == "name":
            dotted = f"{callee[1][1]}.{callee[2]}"
            if dotted in SKIPPED_CALLS and not args:
                self.skipped.append(dotted)
                return None
        raise CsError(f"call {callee!r} is not in the subset")

    # statements
    def run(self, s):
        k = s[0]
        if k == "block":
            self.frames.append({})
            try:
                for x in s[1]:
                    self.run(x)
            finally:
                self.frames.pop()
            return
        if k == "decl":
            _, t, decls = s
            for name, init in decls:
                v = coerce(t, self.ev(init)) if init is not None else default_of(t)
                self.frames[-1][name] = [t, v]
            return
        if k == "expr":
            self.ev(s[1])
            return
        if k == "for":
            _, init, cond, steps, body = s
            self.frames.append({})
            try:
                if init is not None:
                    self.run(init)
                while cond is None or self.ev(cond):
                    self.run(body)
                    for st in steps:
                        self.ev(st)
            finally:
                self.frames.pop()
            return
        if k == "if":
            _, cond, then, els = s
            if self.ev(cond):
                self.run(then)
            elif els is not None:
                self.run(els)
            return
        raise CsError(f"statement {k} is not in the subset")


# ---------------------------------------------------------------- source extraction

def read(path):
    with open(path, encoding="utf-8") as fh:
        return fh.read()


def const_count(path, cls):
    src = read(path)
    found = re.findall(r"public static readonly ushort Count = (\d+);", src)
    if len(found) != 1:
        raise CsError(f"{os.path.relpath(path, ROOT)}: expected one Count, found {len(found)}")
    return int(found[0])


def initialize_body(src):
    m = re.search(r"public static void Initialize\(\)\s*\{", src)
    if not m:
        raise CsError("MapHelper.Initialize not found")
    depth = 0
    i = m.end() - 1
    start = i
    while True:
        c = src[i]
        if c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
            if depth == 0:
                break
        i += 1
    body = src[start + 1:i]
    if '"' in body:
        raise CsError("a string literal in Initialize (not in the subset)")
    return body, src.count("\n", 0, m.start()) + 1, src.count("\n", 0, i) + 1


def static_declarations(src):
    out = {}
    for name, typ in STATIC_NAMES.items():
        m = re.search(r"(?:public|private|internal)\s+static\s+(?:readonly\s+)?([A-Za-z_]\w*(?:\[\])?)\s+" + name + r"\s*;", src)
        if not m:
            raise CsError(f"static field {name} not declared as expected")
        if m.group(1) != typ:
            raise CsError(f"static field {name} is {m.group(1)}, expected {typ}")
        out[name] = typ
    return out


def check_multiply_body(src):
    m = re.search(r"public static Color MultiplyMapColor\(Color color, float multiplier\)\s*\{(.*?)\n\t\}", src, re.S)
    if not m:
        raise CsError("MultiplyMapColor not found")
    body = re.sub(r"\s+", " ", m.group(1)).strip()
    if body != "byte a = color.A; color *= multiplier; color.A = a; return color;":
        raise CsError(f"MultiplyMapColor body changed: {body!r}")


# ---------------------------------------------------------------- run and check

def generate():
    src = read(MAPHELPER)
    check_multiply_body(src)
    tile_count = const_count(TILEID, "TileID")
    wall_count = const_count(WALLID, "WallID")
    body, first_line, last_line = initialize_body(src)
    decl_types = static_declarations(src)

    statics = {name: [decl_types[name], None] for name in STATIC_NAMES}
    constants = {("TileID", "Count"): tile_count, ("WallID", "Count"): wall_count}
    interp = Interp(statics, constants)
    interp.skipped = []
    stmts = Parser(tokenize(body)).block_body_top()
    interp.frames = [{}]
    for s in stmts:
        interp.run(s)
    top = interp.frames[0]
    arr = top["array"][1]
    arr4 = top["array4"][1]

    def value(name):
        v = statics[name][1]
        if v is None:
            raise CsError(f"static {name} was never assigned")
        return v

    color_lookup = value("colorLookup")
    tile_opts = value("tileOptionCounts")
    wall_opts = value("wallOptionCounts")
    tile_lookup = value("tileLookup")
    wall_lookup = value("wallLookup")
    snow = value("snowTypes")
    pos = {n: value(n) for n in ("tilePosition", "wallPosition", "liquidPosition", "skyPosition", "dirtPosition",
                                  "rockPosition", "hellPosition", "wallRangeStart", "wallRangeEnd")}

    # structural checks (each one a hard failure)
    checks = []

    def check(ok, text):
        checks.append((ok, text))
        if not ok:
            raise CsError("check failed: " + text)

    check(len(tile_opts) == tile_count and len(tile_lookup) == tile_count, f"tile tables have TileID.Count = {tile_count} rows")
    check(len(wall_opts) == wall_count and len(wall_lookup) == wall_count, f"wall tables have WallID.Count = {wall_count} rows")
    check(len(arr) == tile_count and len(arr4) == wall_count, "the work arrays have the Count sizes")
    for name, t in (("colorLookup", color_lookup), ("tileLookup", tile_lookup), ("wallLookup", wall_lookup),
                    ("tileOptionCounts", tile_opts), ("wallOptionCounts", wall_opts)):
        bad = [i for i, w in enumerate(t.writes) if w != 1]
        check(not bad, f"{name}: every index written exactly once ({len(bad)} exceptions)")
    check(all(0 <= c <= 13 for c in tile_opts), "tile option counts are 0..13")
    check(all(0 <= c <= 2 for c in wall_opts), "wall option counts are 0..2")
    check(all(0 <= v <= 65535 for v in tile_lookup + wall_lookup), "lookups fit in ushort")
    check(pos["tilePosition"] == 1, "tilePosition is 1 (entry 0 is the transparent entry)")
    check(color_lookup[0] == (0, 0, 0, 0), "colorLookup[0] is Color.Transparent")
    check(pos["wallPosition"] == 1 + sum(tile_opts), "wallPosition = 1 + the tile options")
    check(pos["wallRangeStart"] == pos["wallPosition"], "wallRangeStart is the first wall entry")
    check(pos["wallRangeEnd"] == pos["wallPosition"] + sum(wall_opts), "wallRangeEnd is after the wall entries")
    check(pos["liquidPosition"] == pos["wallRangeEnd"], "liquidPosition follows the walls")
    check(pos["skyPosition"] == pos["liquidPosition"] + 4, "4 liquid entries")
    check(pos["dirtPosition"] == pos["skyPosition"] + 256, "256 sky entries")
    check(pos["rockPosition"] == pos["dirtPosition"] + 256, "256 dirt entries")
    check(pos["hellPosition"] == pos["rockPosition"] + 256, "256 rock entries")
    check(len(color_lookup) == pos["hellPosition"] + 1, "one underworld entry ends colorLookup")
    check(len(color_lookup) == 1 + sum(tile_opts) + sum(wall_opts) + 773, "the length is 774 + the option totals")
    check(len(snow) == 6, "six snow types")
    # the option counts are the leading non-transparent entries of each row (gaps would be a C# surprise)
    gaps = []
    for i in range(tile_count):
        row = arr[i]
        n = 0
        while n < 13 and row[n] != (0, 0, 0, 0):
            n += 1
        if any(row[j] != (0, 0, 0, 0) for j in range(n, 13)):
            gaps.append(("tile", i))
        if n != tile_opts[i]:
            raise CsError(f"tile {i}: count {tile_opts[i]} differs from the rows")
    for i in range(wall_count):
        row = arr4[i]
        n = 0
        while n < 2 and row[n] != (0, 0, 0, 0):
            n += 1
        if any(row[j] != (0, 0, 0, 0) for j in range(n, 2)):
            gaps.append(("wall", i))
        if n != wall_opts[i]:
            raise CsError(f"wall {i}: count {wall_opts[i]} differs from the rows")
    check(not gaps, f"no row has a transparent entry before a set one ({len(gaps)} rows)")

    return {
        "color_lookup": list(color_lookup),
        "tile_lookup": list(tile_lookup),
        "tile_opts": list(tile_opts),
        "wall_lookup": list(wall_lookup),
        "wall_opts": list(wall_opts),
        "snow": list(snow),
        "pos": pos,
        "tile_count": tile_count,
        "wall_count": wall_count,
        "checks": checks,
        "skipped": interp.skipped,
        "source_lines": (first_line, last_line),
        "source_sha256": hashlib.sha256(src.encode("utf-8")).hexdigest(),
        "tile_rows_nonzero": sum(1 for c in tile_opts if c),
        "wall_rows_nonzero": sum(1 for c in wall_opts if c),
    }


def rust_text(d):
    def arr_u16(name, vals):
        items = ", ".join(str(v) for v in vals)
        return f"#[rustfmt::skip]\npub static {name}: &[u16] = &[{items}];\n"

    def arr_i32(name, vals):
        items = ", ".join(str(v) for v in vals)
        return f"#[rustfmt::skip]\npub static {name}: &[i32] = &[{items}];\n"

    lines = []
    for c in d["color_lookup"]:
        lines.append(f"[{c[0]}, {c[1]}, {c[2]}, {c[3]}],")
    colors = "\n".join(
        "    " + " ".join(lines[i:i + 6]) for i in range(0, len(lines), 6)
    )
    p = d["pos"]
    first, last = d["source_lines"]
    out = f"""//! GENERATED by `tools/gen-map-tables.py` from `pristine/Terraria/Map/MapHelper.cs` (`MapHelper.Initialize`, lines
//! {first}-{last}; source sha256 {d["source_sha256"]}), plan 70 part 8f3a2. Do not edit by hand: re-run the generator.
//!
//! The discovered map's colour lookup and option tables, as vanilla builds them: `colorLookup` (the colour of each
//! map entry), `tileLookup`/`tileOptionCounts` and `wallLookup`/`wallOptionCounts` (the first entry and the option count
//! of each tile and wall type), the layer positions, and `snowTypes`. Read by `MapTables::vanilla()` (`map_colour.rs`).
//! The generator runs the method's own statements in order, so every index equals the C# index.

use crate::map_colour::MapTables;

/// `TileID.Count` and `WallID.Count` (pristine `ID/TileID.cs` and `ID/WallID.cs`).
pub const TILE_COUNT: i32 = {d["tile_count"]};
pub const WALL_COUNT: i32 = {d["wall_count"]};

/// `colorLookup` (length {len(d["color_lookup"])}): `[r, g, b, a]` per map entry; entry 0 is `Color.Transparent`.
#[rustfmt::skip]
pub static COLOR_LOOKUP: &[[u8; 4]] = &[
{colors}
];

{arr_u16("TILE_LOOKUP", d["tile_lookup"]).rstrip()}

{arr_i32("TILE_OPTION_COUNTS", d["tile_opts"]).rstrip()}

{arr_u16("WALL_LOOKUP", d["wall_lookup"]).rstrip()}

{arr_i32("WALL_OPTION_COUNTS", d["wall_opts"]).rstrip()}

{arr_u16("SNOW_TYPES", d["snow"]).rstrip()}

pub const LIQUID_POSITION: u16 = {p["liquidPosition"]};
pub const SKY_POSITION: u16 = {p["skyPosition"]};
pub const DIRT_POSITION: u16 = {p["dirtPosition"]};
pub const ROCK_POSITION: u16 = {p["rockPosition"]};
pub const HELL_POSITION: u16 = {p["hellPosition"]};
pub const WALL_RANGE_START: u16 = {p["wallRangeStart"]};
pub const WALL_RANGE_END: u16 = {p["wallRangeEnd"]};

/// The vanilla tables (the same values as `MapHelper` after `Initialize`).
pub fn vanilla() -> MapTables {{
    MapTables {{
        color_lookup: COLOR_LOOKUP.to_vec(),
        tile_lookup: TILE_LOOKUP.to_vec(),
        tile_option_counts: TILE_OPTION_COUNTS.to_vec(),
        wall_lookup: WALL_LOOKUP.to_vec(),
        wall_option_counts: WALL_OPTION_COUNTS.to_vec(),
        tile_count: TILE_COUNT,
        wall_count: WALL_COUNT,
        liquid_position: LIQUID_POSITION,
        sky_position: SKY_POSITION,
        dirt_position: DIRT_POSITION,
        rock_position: ROCK_POSITION,
        hell_position: HELL_POSITION,
        snow_types: SNOW_TYPES.to_vec(),
        wall_range_start: WALL_RANGE_START,
        wall_range_end: WALL_RANGE_END,
    }}
}}
"""
    return out


def main(argv):
    check_only = "--check" in argv
    try:
        d = generate()
    except CsError as err:
        print(f"gen-map-tables: {err}", file=sys.stderr)
        return 2
    text = rust_text(d)
    for ok, what in d["checks"]:
        print(("ok   " if ok else "FAIL ") + what)
    print(f"colorLookup {len(d['color_lookup'])} entries; tile rows with options {d['tile_rows_nonzero']}/{d['tile_count']}; "
          f"wall rows with options {d['wall_rows_nonzero']}/{d['wall_count']}; "
          f"skipped calls {d['skipped']}")
    if check_only:
        on_disk = read(OUT) if os.path.exists(OUT) else ""
        if on_disk != text:
            print(f"gen-map-tables: {os.path.relpath(OUT, ROOT)} differs from the generator", file=sys.stderr)
            return 1
        print("up to date")
        return 0
    with open(OUT, "w", encoding="utf-8", newline="\n") as fh:
        fh.write(text)
    print(f"wrote {os.path.relpath(OUT, ROOT)} ({len(text)} bytes)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
