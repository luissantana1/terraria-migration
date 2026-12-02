#!/usr/bin/env python3
"""GENERATED-SOURCE TOOL (plans/59 ABI 41 step 2): the travel shop's tables as data.

Reads pristine Chest.cs (read only) and emits rust/crates/terraria_rs/src/item/travel_shop_table.rs:

- `SetupTravelShop_GetItem` and `SetupTravelShop_GetPainting`: statement trees (`if`, `it = N`, `it = N + Main.rand.Next(M)`,
  `return`) over conditions built from `playerWithHighestLuck.RollLuck(rarity[k]) == 0` (a draw), `minimumRarity <= k`
  (and its `>` form) and the world flags (`TravelWorld`). `&&`, `||`, `!` and parentheses keep C#'s short-circuit order.
- `SetupTravelShop_AddToShop`: the rows an item adds after itself (`travelShop[count] = M; count++;`) and the 3637 switch.
- The world flags: every `Main.x` / `NPC.x` / `WorldGen.x` read is checked to be a pristine `bool` (declaration index).

The rest of SetupTravelShop (the main body, `CanAddItemToShop`, `AdjustSlotRarities`) is native in `travel_shop.rs`.
Any other statement or condition is a generator error (exit 2), never a skipped row.

Usage: gen-travel-shop.py [--check]
"""
import importlib.util
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PRISTINE = os.path.join(os.path.dirname(ROOT), "terraria-reference", "decompiled-pristine", "Terraria")
CHEST_CS = os.path.join(PRISTINE, "Chest.cs")
OUT = os.path.join(ROOT, "rust", "crates", "terraria_rs", "src", "item", "travel_shop_table.rs")

_spec = importlib.util.spec_from_file_location("gen_shop", os.path.join(ROOT, "tools", "gen-shop.py"))
_gs = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_gs)
Unsupported = _gs.Unsupported

# World flags read by the main body (native), besides those the tables read.
MAIN_BODY_FLAGS = [
    "Main.expertMode",
    "NPC.peddlersSatchelWasUsed",
    "Main.tenthAnniversaryWorld",
    "Main.getGoodWorld",
    "Main.hardMode",
]

FLAG_PATH_RE = re.compile(r"(Main|NPC|WorldGen)\.[A-Za-z_]\w*")


def snake(name):
    return re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", name).lower()


def pascal(name):
    return name[:1].upper() + name[1:]


def method_body(lines, header):
    start = next(i for i, l in enumerate(lines) if l.strip().startswith(header))
    if lines[start + 1] != "\t{":
        raise Unsupported(f"{header}: no body at line {start + 2}")
    end = next(i for i in range(start + 2, len(lines)) if lines[i] == "\t}")
    return lines[start + 2 : end]


class TsParser:
    def __init__(self, toks):
        self.t = toks
        self.i = 0
        self.flags = set()

    def peek(self, k=0):
        j = self.i + k
        return self.t[j] if j < len(self.t) else ("eof", None)

    def val(self, k=0):
        return self.peek(k)[1]

    def take(self, want=None):
        kind, v = self.peek()
        if want is not None and v != want:
            raise Unsupported(f"expected {want!r} got {v!r} at token {self.i}")
        self.i += 1
        return v

    def int_lit(self):
        kind, v = self.peek()
        if kind != "int":
            raise Unsupported(f"expected an int literal, got {v!r}")
        self.take()
        return v

    # statements
    def block(self):
        self.take("{")
        out = []
        while self.val() != "}":
            out.append(self.stmt())
        self.take("}")
        return out

    def stmt(self):
        v = self.val()
        if v == "if":
            self.take("if")
            self.take("(")
            c = self.or_()
            self.take(")")
            body = self.block()
            if self.val() == "else":
                raise Unsupported("else in a rarity table (not expressed)")
            return ("if", c, body)
        if v == "return":
            self.take("return")
            self.take(";")
            return ("return",)
        if v == "it":
            self.take("it")
            self.take("=")
            value = self.value()
            self.take(";")
            return ("set", value)
        raise Unsupported(f"statement starting {v!r}")

    def value(self):
        v = self.int_lit()
        if self.val() == "+":
            self.take("+")
            if self.val() != "Main.rand.Next":
                raise Unsupported("a sum other than with Main.rand.Next")
            self.take()
            self.take("(")
            n = self.int_lit()
            self.take(")")
            return ("plus_rand", v, n)
        return ("const", v)

    # conditions (C# precedence: ! over && over ||)
    def or_(self):
        parts = [self.and_()]
        while self.val() == "||":
            self.take("||")
            parts.append(self.and_())
        return parts[0] if len(parts) == 1 else ("or", parts)

    def and_(self):
        parts = [self.unary()]
        while self.val() == "&&":
            self.take("&&")
            parts.append(self.unary())
        return parts[0] if len(parts) == 1 else ("and", parts)

    def unary(self):
        if self.val() == "!":
            self.take("!")
            return ("not", self.unary())
        if self.val() == "(":
            self.take("(")
            c = self.or_()
            self.take(")")
            return c
        return self.atom()

    def atom(self):
        v = self.val()
        if v == "minimumRarity":
            self.take()
            op = self.take()
            k = self.int_lit()
            if op == "<=":
                return ("min_le", k)
            if op == ">":
                return ("not", ("min_le", k))
            raise Unsupported(f"minimumRarity {op}")
        if v == "playerWithHighestLuck.RollLuck":
            self.take()
            self.take("(")
            self.take("rarity")
            self.take("[")
            k = self.int_lit()
            if not 0 <= k < 6:
                raise Unsupported(f"rarity[{k}] is outside the six rarity slots")
            self.take("]")
            self.take(")")
            self.take("==")
            if self.int_lit() != 0:
                raise Unsupported("RollLuck compared with something other than 0")
            return ("roll0", k)
        if v and FLAG_PATH_RE.fullmatch(v):
            self.take()
            self.flags.add(v)
            return ("flag", v)
        raise Unsupported(f"condition term {v!r}")


def check_flag(path):
    kind = _gs.kind_of_member(path.split(".")[-1], _gs.owner_file(path), _gs.decls()[0])
    if kind != "Bool":
        raise Unsupported(f"{path} is {kind}, not a bool")


def parse_roll_method(lines, header):
    body = method_body(lines, header)
    p = TsParser(_gs.tokenize("\n".join(body)))
    stmts = []
    while p.i < len(p.t):
        stmts.append(p.stmt())
    for f in p.flags:
        check_flag(f)
    return stmts, p.flags


def parse_add_to_shop(lines):
    """The rows after an item (`if (itemID == N) { travelShop[count] = M; count++; ... }`) and the 3637 switch."""
    body = [l.strip() for l in method_body(lines, "public static void SetupTravelShop_AddToShop(")]
    extras = []
    switch_rows = None
    i = 0
    while i < len(body):
        m = re.fullmatch(r"if \(itemID == (\d+)\)", body[i])
        if not m:
            i += 1
            continue
        item = int(m.group(1))
        if body[i + 1] != "{":
            raise Unsupported("if without braces in AddToShop")
        j = i + 2
        inner = []
        depth = 0
        while True:
            if body[j] == "{":
                depth += 1
            elif body[j] == "}":
                if depth == 0:
                    break
                depth -= 1
            inner.append(body[j])
            j += 1
        if item == 0:  # `if (itemID == 0) { return; }`: nothing to add
            i = j + 1
            continue
        if item == 3637:
            if inner[0] != "count--;" or inner[1] != "switch (Main.rand.Next(6))" or inner[2] != "{":
                raise Unsupported("the 3637 block is not the expected switch")
            rows = []
            k = 3
            while inner[k] != "}":
                cm = re.fullmatch(r"case (\d+):", inner[k])
                if not cm or int(cm.group(1)) != len(rows):
                    raise Unsupported(f"3637 switch case {inner[k]!r} out of order")
                a = re.fullmatch(r"Main\.travelShop\[count\+\+\] = (\d+);", inner[k + 1])
                b = re.fullmatch(r"Main\.travelShop\[count\+\+\] = (\d+);", inner[k + 2])
                if not a or not b or inner[k + 3] != "break;":
                    raise Unsupported("3637 case is not two rows and a break")
                rows.append([int(a.group(1)), int(b.group(1))])
                k += 4
            switch_rows = rows
        else:
            values = []
            k = 0
            while k < len(inner):
                a = re.fullmatch(r"Main\.travelShop\[count\] = (\d+);", inner[k])
                if not a or inner[k + 1] != "count++;":
                    raise Unsupported(f"AddToShop row {inner[k]!r} for item {item}")
                values.append(int(a.group(1)))
                k += 2
            extras.append((item, values))
        i = j + 1
    if switch_rows is None:
        raise Unsupported("the 3637 switch was not found")
    return extras, switch_rows


def cond_rust(c):
    k = c[0]
    if k == "and":
        return "TsCond::And(&[" + ", ".join(cond_rust(x) for x in c[1]) + "])"
    if k == "or":
        return "TsCond::Or(&[" + ", ".join(cond_rust(x) for x in c[1]) + "])"
    if k == "not":
        return f"TsCond::Not(&{cond_rust(c[1])})"
    if k == "flag":
        return f"TsCond::Flag(TsFlag::{pascal(c[1].split('.')[-1])})"
    if k == "min_le":
        return f"TsCond::MinRarityLe({c[1]})"
    if k == "roll0":
        return f"TsCond::RollLuckIsZero({c[1]})"
    raise Unsupported(f"cond {k}")


def stmts_rust(stmts, ind):
    pad = " " * ind
    out = []
    for s in stmts:
        if s[0] == "if":
            out.append(f"{pad}TsStmt::If(&{cond_rust(s[1])}, &[")
            out += stmts_rust(s[2], ind + 4)
            out.append(f"{pad}]),")
        elif s[0] == "set":
            v = s[1]
            if v[0] == "const":
                out.append(f"{pad}TsStmt::Set(TsVal::Const({v[1]})),")
            else:
                out.append(f"{pad}TsStmt::Set(TsVal::PlusNext({v[1]}, {v[2]})),")
        elif s[0] == "return":
            out.append(f"{pad}TsStmt::Return,")
        else:
            raise Unsupported(f"stmt {s[0]}")
    return out


def render():
    lines = open(CHEST_CS, encoding="utf-8").read().split("\n")
    get_item, flags_a = parse_roll_method(lines, "public static void SetupTravelShop_GetItem(")
    painting, flags_b = parse_roll_method(lines, "public static void SetupTravelShop_GetPainting(")
    extras, switch_rows = parse_add_to_shop(lines)
    for f in MAIN_BODY_FLAGS:
        check_flag(f)
    flags = sorted(flags_a | flags_b | set(MAIN_BODY_FLAGS))
    out = [
        "//! GENERATED by tools/gen-travel-shop.py from pristine Chest.cs (plans/59 ABI 41 step 2). Do not edit.",
        "//!",
        "//! The travel shop's rarity tables as data: `SetupTravelShop_GetItem` and `_GetPainting` as statement trees,",
        "//! `_AddToShop`'s extra rows and its 3637 switch. The draws (`RollLuck`, `Main.rand.Next`) and the world flags are",
        "//! inputs (`travel_shop.rs`).",
        "",
        "#![allow(clippy::all)]",
        "",
        "/// A world flag the tables read (a pristine `bool`).",
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]",
        "pub enum TsFlag {",
    ]
    out += [f"    {pascal(f.split('.')[-1])}," for f in flags]
    out += [
        "}",
        "",
        "/// The world's flags, read by the tables and the main body (`Main.*`, `NPC.*`, `WorldGen.*`).",
        "#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]",
        "pub struct TravelWorld {",
    ]
    for f in flags:
        out.append(f"    /// `{f}`")
        out.append(f"    pub {snake(f.split('.')[-1])}: bool,")
    out += [
        "}",
        "",
        "impl TravelWorld {",
        "    /// The value of one flag.",
        "    pub fn flag(&self, f: TsFlag) -> bool {",
        "        match f {",
    ]
    out += [f"            TsFlag::{pascal(f.split('.')[-1])} => self.{snake(f.split('.')[-1])}," for f in flags]
    out += [
        "        }",
        "    }",
        "}",
        "",
        "/// A condition. `RollLuckIsZero(k)` draws `RollLuck(rarity[k])` (the draw happens when it is evaluated).",
        "#[derive(Clone, Copy, Debug)]",
        "pub enum TsCond {",
        "    And(&'static [TsCond]),",
        "    Or(&'static [TsCond]),",
        "    Not(&'static TsCond),",
        "    Flag(TsFlag),",
        "    /// `minimumRarity <= k`.",
        "    MinRarityLe(i32),",
        "    /// `playerWithHighestLuck.RollLuck(rarity[k]) == 0`.",
        "    RollLuckIsZero(u8),",
        "}",
        "",
        "/// A value assigned to `it`: a constant, or `base + Main.rand.Next(n)` (one draw).",
        "#[derive(Clone, Copy, Debug)]",
        "pub enum TsVal {",
        "    Const(i32),",
        "    PlusNext(i32, i32),",
        "}",
        "",
        "/// A statement of the rarity tables.",
        "#[derive(Clone, Copy, Debug)]",
        "pub enum TsStmt {",
        "    If(&'static TsCond, &'static [TsStmt]),",
        "    Set(TsVal),",
        "    Return,",
        "}",
        "",
        "/// `SetupTravelShop_GetItem` (Chest.cs 978-1267), the body in source order.",
        "pub static GET_ITEM: &[TsStmt] = &[",
    ]
    out += stmts_rust(get_item, 4)
    out += ["];", "", "/// `SetupTravelShop_GetPainting` (Chest.cs 815-948), the body in source order.", "pub static GET_PAINTING: &[TsStmt] = &["]
    out += stmts_rust(painting, 4)
    out += ["];", "", "/// `SetupTravelShop_AddToShop`'s extra rows: an item that adds the listed items after itself, in source order."]
    out.append("pub static ADD_TO_SHOP_EXTRAS: &[(i32, &[i32])] = &[")
    for item, values in extras:
        out.append(f"    ({item}, &[{', '.join(str(v) for v in values)}]),")
    out += ["];", "", "/// `SetupTravelShop_AddToShop`'s 3637 switch: case k adds these two rows (`Main.rand.Next(6)` picks k)."]
    out.append("pub static ADD_TO_SHOP_3637: &[[i32; 2]] = &[")
    for a, b in switch_rows:
        out.append(f"    [{a}, {b}],")
    out += ["];", ""]
    return "\n".join(out), flags


CS_OUT = os.path.join(ROOT, "csharp", "common", "PortDiag", "TravelShopPack.g.cs")


def render_cs(flags):
    """TravelShopPack.g.cs: the world flags in TsFlag order (each a pristine bool read, the path as C# text)."""
    lines = [
        "// GENERATED by tools/gen-travel-shop.py from pristine Chest.cs (plans/59 ABI 41 step 2). Do not edit.",
        "// dst[k] is the flag of TsFlag variant k (rust item/travel_shop_table.rs); the order is the generator's.",
        "",
        "namespace Terraria.PortDiag;",
        "",
        "internal static class TravelShopPack",
        "{",
        "\t/// The names of the flags in TsFlag order (checked against the native enum at startup).",
        "\tinternal static readonly string[] FlagNames = {",
    ]
    lines += [f'\t\t"{pascal(f.split(".")[-1])}",' for f in flags]
    lines += ["\t};", "", "\t/// Reads every flag into dst (length = the flag count).", "\tinternal static void Flags(bool[] dst)", "\t{"]
    lines += [f"\t\tdst[{k}] = {f};" for k, f in enumerate(flags)]
    lines += ["\t}", "}", ""]
    return "\n".join(lines)


def main():
    check = "--check" in sys.argv
    text, flags = render()
    cs_text = render_cs(flags)
    if check:
        cur = open(OUT, encoding="utf-8").read() if os.path.exists(OUT) else ""
        cur_cs = open(CS_OUT, encoding="utf-8").read() if os.path.exists(CS_OUT) else ""
        if cur != text or cur_cs != cs_text:
            print(f"{OUT if cur != text else CS_OUT} would change", file=sys.stderr)
            sys.exit(1)
        print("travel shop table is current; TravelShopPack.g.cs is current")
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
        print("gen-travel-shop: unsupported:", e, file=sys.stderr)
        sys.exit(2)
