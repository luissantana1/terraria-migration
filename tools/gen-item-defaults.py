#!/usr/bin/env python3
"""Generate the item defaults table (plans/59-item-module-roadmap.md, D3, I36-001).

Pristine `Item.SetDefaults(type)` runs `SetDefaults1..5` (one switch per id range, plus `if`/`switch` blocks that
add more cases), then a list of type-specific post-steps. This script reads the pristine source (plain file reads;
no game run, no oracle) and turns the statements of the five `SetDefaultsN` methods into a small op tree:

  Set(field, literal)     `field = <int | float | bool literal>;` on a field of ItemRecord
  Helper(name, args)      a `DefaultTo*` / `SetWeaponValues` / `SetShopValues` / `SetFoodDefaults` call with literal args
  Raw(id)                 any other statement, or a whole `if` / `switch` the table cannot express yet (text kept)
  Switch(cases, default)  `switch (type)`: case labels (ints) and their op lists
  If(cond, then, else)    `if (type == N)` / `if (type >= A && type <= B)` (and `else`): cond is Eq or Range
  Return                  `return;` (ends the SetDefaultsN call, as in C#)

The op lists keep source order. Anything the table cannot express is Raw, so the Rust side can refuse it
(never silently skip it). Re-running on unchanged input is a fixed point.

Outputs (committed; the decompiled source is not):
  rust/crates/terraria_rs/src/item/defaults_table.rs   GENERATED: ITEM_DEFAULT_OPS, RAW_TEXT, HELPER_NAMES, set_item_field
  (the coverage counts are printed; -v lists every Raw statement)

Usage: tools/gen-item-defaults.py [--check] [-v]   (--check: exit 1 if the output would change)
"""
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PRISTINE = os.path.join(os.path.dirname(ROOT), "terraria-reference", "decompiled-pristine", "Terraria")
ITEM_CS = os.path.join(PRISTINE, "Item.cs")
RECORD_RS = os.path.join(ROOT, "rust", "crates", "terraria_rs", "src", "item_record.rs")
OUT = os.path.join(ROOT, "rust", "crates", "terraria_rs", "src", "item", "defaults_table.rs")

SET_METHODS = ["SetDefaults1", "SetDefaults2", "SetDefaults3", "SetDefaults4", "SetDefaults5"]
HELPER_RE = re.compile(r"^(DefaultTo\w+|SetWeaponValues|SetShopValues|SetFoodDefaults|SetDefaults[1-5])$")
INT_RE = re.compile(r"^-?\d+$")
FLOAT_RE = re.compile(r"^-?(\d+\.\d*|\.\d+|\d+)f?$")


def load_record_fields():
    """C# name -> (rust name, rust type) from the generated ItemRecord doc comments."""
    text = open(RECORD_RS, encoding="utf-8").read()
    fields = {}
    pat = re.compile(r"/// `(\w+) \((\w+)\)`\n\s*pub (\w+): ([\w\d]+),")
    for m in pat.finditer(text):
        fields[m.group(1)] = (m.group(3), m.group(4), m.group(2))
    return fields


def find_method(lines, name):
    """Return (start, end) line indexes (exclusive end) of the body of `private void name(int type)`."""
    head = re.compile(r"^\t(private|public|internal) void " + name + r"\(int type\)\s*$")
    for i, l in enumerate(lines):
        if head.match(l):
            j = i + 1
            while lines[j].strip() != "{":
                j += 1
            depth = 0
            for k in range(j, len(lines)):
                depth += lines[k].count("{") - lines[k].count("}")
                if depth == 0:
                    return j + 1, k
    raise SystemExit(f"method {name} not found")


class Parser:
    def __init__(self, lines, fields):
        self.lines = lines
        self.fields = fields
        self.raw = []  # raw texts
        self.stats = {"set": 0, "helper": 0, "raw": 0, "switch": 0, "if": 0, "return": 0, "raw_if": 0,
                      "raw_block": 0}

    def raw_op(self, text):
        self.raw.append(" ".join(text.split()))
        self.stats["raw"] += 1
        return ("Raw", len(self.raw) - 1)

    def block_end(self, i, end):
        """Index of the line that closes the first '{' block at or after line i (depth returns to 0)."""
        depth = 0
        opened = False
        for k in range(i, end):
            d = self.lines[k].count("{") - self.lines[k].count("}")
            if self.lines[k].count("{"):
                opened = True
            depth += d
            if opened and depth == 0:
                return k
        raise SystemExit(f"unbalanced block at line {i + 1}")

    def literal(self, expr, cs_type):
        """A Lit tuple for a literal expression assigned to a field of cs_type, or None."""
        e = expr.strip()
        if e in ("true", "false"):
            return ("I", 1 if e == "true" else 0) if cs_type == "bool" else None
        if INT_RE.match(e):
            v = int(e)
            if cs_type in ("float", "double"):
                return ("F", float(v))
            if cs_type in ("int", "short", "byte", "ushort", "uint", "sbyte"):
                return ("I", v)
            return None
        if FLOAT_RE.match(e) and (e.endswith("f") or "." in e) and cs_type == "float":
            return ("F", float(e.rstrip("f")))
        return None

    def statement(self, i, end):
        """Parse the statement starting at line i. Return (ops, next_index)."""
        s = self.lines[i].strip()
        if s == "" :
            return [], i + 1
        if s == "break;":
            return [], i + 1
        if s == "return;":
            self.stats["return"] += 1
            return [("Return",)], i + 1
        if s.startswith("switch (") :
            return self.switch(i, end)
        if s.startswith("if ("):
            return self.if_chain(i, end)
        if s == "{":
            close = self.block_end(i, end)
            return self.statements(i + 1, close), close + 1
        if re.match(r"^(for|foreach|while|do|using|lock|try|else)\b", s):
            close = self.block_end(i, end)
            self.stats["raw_block"] += 1
            return [self.raw_op(" ".join(l.strip() for l in self.lines[i:close + 1]))], close + 1
        j = i
        text = s
        while not text.endswith(";") and j + 1 < end:
            j += 1
            text += " " + self.lines[j].strip()
        m = re.match(r"^(\w+) = (.+);$", text)
        if m and m.group(1) in self.fields:
            rs_name, rs_type, cs_type = self.fields[m.group(1)]
            lit = self.literal(m.group(2), cs_type)
            if lit is not None:
                self.stats["set"] += 1
                return [("Set", m.group(1), rs_name, lit)], j + 1
        m = re.match(r"^(\w+)\((.*)\);$", text)
        if m and HELPER_RE.match(m.group(1)):
            args = [a.strip() for a in m.group(2).split(",")] if m.group(2).strip() else []
            lits = []
            ok = True
            for a in args:
                if INT_RE.match(a):
                    lits.append(("I", int(a)))
                elif FLOAT_RE.match(a) and (a.endswith("f") or "." in a):
                    lits.append(("F", float(a.rstrip("f"))))
                elif a in ("true", "false"):
                    lits.append(("I", 1 if a == "true" else 0))
                else:
                    ok = False
                    break
            if ok:
                self.stats["helper"] += 1
                return [("Helper", m.group(1), lits)], j + 1
        return [self.raw_op(text)], j + 1

    def statements(self, i, end):
        ops = []
        while i < end:
            got, i = self.statement(i, end)
            ops.extend(got)
        return ops

    def switch(self, i, end):
        b = i + 1
        while self.lines[b].strip() != "{":
            b += 1
        close = self.block_end(b, end)
        # case labels sit at the switch's own indentation (exactly two tabs inside the method)
        positions = []
        for k in range(b + 1, close):
            m = re.match(r"^\t\t(case (-?\d+)|default):$", self.lines[k])
            if m:
                positions.append((k, int(m.group(2)) if m.group(2) else "default"))
        cases = []
        default = []
        pending = []
        for idx, (k, lab) in enumerate(positions):
            nxt = positions[idx + 1][0] if idx + 1 < len(positions) else close
            body = self.statements(k + 1, nxt)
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

    def cond(self, text):
        t = text.strip().rstrip("{").strip()
        m = re.match(r"^if \(type == (-?\d+)\)$", t)
        if m:
            return ("Eq", int(m.group(1)), None)
        m = re.match(r"^if \(type >= (-?\d+) && type <= (-?\d+)\)$", t)
        if m:
            return ("Range", int(m.group(1)), int(m.group(2)))
        return None

    def if_chain(self, i, end):
        """`if (c) {A} else {B}` or `if (c) {A} else if (...) {...}`. Non-type conditions stay raw (whole chain)."""
        c = self.cond(self.lines[i])
        close = self.block_end(i, end)
        k = close
        # an else on the line after the closing brace, followed by its block or by another if
        if c is None:
            while k + 1 < end and self.lines[k + 1].strip().startswith("else"):
                k = self.block_end(k + 1, end)
            self.stats["raw_if"] += 1
            return [self.raw_op(" ".join(l.strip() for l in self.lines[i:k + 1]))], k + 1
        then_ops = self.statements(i + 2, close)  # line i+1 is the '{' of the then-block
        self.stats["if"] += 1
        else_ops = []
        if k + 1 < end and self.lines[k + 1].strip().startswith("else"):
            head = self.lines[k + 1].strip()
            if head.startswith("else if"):
                nested, nk = self.if_chain(k + 1, end)
                return [("If", c, then_ops, nested)], nk
            open_line = k + 2 if head == "else" else k + 1
            close2 = self.block_end(open_line, end)
            else_ops = self.statements(open_line + 1, close2)
            return [("If", c, then_ops, else_ops)], close2 + 1
        return [("If", c, then_ops, else_ops)], k + 1


def rust_lit(lit):
    kind, v = lit
    if kind == "I":
        return f"Lit::I({v})"
    return f"Lit::F({repr(float(v))}f32)"


def render_ops(ops, indent):
    pad = "    " * indent
    out = []
    for op in ops:
        kind = op[0]
        if kind == "Set":
            out.append(f"{pad}DefaultOp::Set {{ field: {FIELD_INDEX[op[2]]}, lit: {rust_lit(op[3])} }},")
        elif kind == "Helper":
            name = op[1]
            args = ", ".join(rust_lit(a) for a in op[2])
            out.append(f"{pad}DefaultOp::Helper {{ kind: {HELPER_INDEX[name]}, args: &[{args}] }},")
        elif kind == "Raw":
            out.append(f"{pad}DefaultOp::Raw({op[1]}),")
        elif kind == "Return":
            out.append(f"{pad}DefaultOp::Return,")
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
            c = op[1]
            if c[0] == "Eq":
                cond = f"Cond::Eq({c[1]})"
            else:
                cond = f"Cond::Range({c[1]}, {c[2]})"
            out.append(f"{pad}DefaultOp::If {{")
            out.append(f"{pad}    cond: {cond},")
            out.append(f"{pad}    then: &[")
            out.extend(render_ops(op[2], indent + 2))
            out.append(f"{pad}    ],")
            out.append(f"{pad}    otherwise: &[")
            out.extend(render_ops(op[3], indent + 2))
            out.append(f"{pad}    ],")
            out.append(f"{pad}}},")
    return out


FIELD_INDEX = {}
HELPER_INDEX = {}


def main():
    check = "--check" in sys.argv
    verbose = "-v" in sys.argv
    lines = open(ITEM_CS, encoding="utf-8").read().split("\n")
    fields = load_record_fields()
    # Record fields in declaration order (the Rust field index is the position in the generated struct).
    rec_text = open(RECORD_RS, encoding="utf-8").read()
    order = re.findall(r"pub (\w+): ([\w\d]+),", rec_text)
    rust_order = [name for name, _ in order]
    for idx, rs in enumerate(rust_order):
        FIELD_INDEX[rs] = idx
    for cs, (rs, _, _) in fields.items():
        FIELD_INDEX[cs] = FIELD_INDEX.get(rs, FIELD_INDEX.get(cs))
    p = Parser(lines, fields)
    per_type = {}
    # Each SetDefaultsN body: top-level statements at the method's own indentation (2 tabs inside the method).
    all_ops = []
    for name in SET_METHODS:
        s, e = find_method(lines, name)
        all_ops.append((name, p.statements(s, e)))
    # Helpers seen in the output (kind indexes assigned in order of first use).
    seen = []

    def collect(ops):
        for op in ops:
            if op[0] == "Helper" and op[1] not in seen:
                seen.append(op[1])
            elif op[0] == "Switch":
                for _, b in op[1]:
                    collect(b)
                collect(op[2])
            elif op[0] == "If":
                collect(op[2])
                collect(op[3])
    for _, ops in all_ops:
        collect(ops)
    for idx, nm in enumerate(seen):
        HELPER_INDEX[nm] = idx

    body = []
    body.append("//! GENERATED by tools/gen-item-defaults.py from pristine Item.cs (plans/59 D3, I36-001). Do not edit.")
    body.append("//!")
    body.append("//! `ITEM_DEFAULT_OPS[i]` is the op list of `SetDefaults1..5` for the method's source order, one entry per")
    body.append("//! method. The interpreter is `item::defaults`.")
    body.append("")
    body.append("#![allow(clippy::all)]")
    body.append("")
    body.append("use super::defaults::{Cond, DefaultOp, Lit};")
    body.append("use super::defaults::RecordField;")
    body.append("use crate::item_record::ItemRecord;")
    body.append("")
    body.append("pub const SET_DEFAULTS_METHODS: usize = %d;" % len(SET_METHODS))
    body.append("")
    body.append("pub static HELPER_NAMES: &[&str] = &[")
    for nm in seen:
        body.append(f'    "{nm}",')
    body.append("];")
    body.append("")
    body.append("pub static RAW_TEXT: &[&str] = &[")
    for t in p.raw:
        body.append("    " + repr(t).replace("'", '"') + ",")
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
    body.append("/// Writes one literal field of the record (the `Set` op). Fields are in the order of `ItemRecord`.")
    body.append("pub fn set_item_field(rec: &mut ItemRecord, field: RecordField, lit: Lit) {")
    body.append("    match field {")
    for idx, rs in enumerate(rust_order):
        rtype = dict(order)[rs]
        if rtype == "f32":
            val = "lit.as_f32()"
        else:
            val = f"lit.as_i64() as {rtype}"
        body.append(f"        {idx} => rec.{rs} = {val},")
    body.append("        _ => unreachable!(),")
    body.append("    }")
    body.append("}")
    text = "\n".join(body) + "\n"

    stats = p.stats
    print(f"statements: set={stats['set']} helper={stats['helper']} raw={stats['raw']} "
          f"switch={stats['switch']} if={stats['if']} raw_if={stats['raw_if']} return={stats['return']}")
    print(f"helpers: {len(seen)} names, raw texts: {len(p.raw)}")
    if verbose:
        for t in p.raw:
            print("RAW:", t[:160])
    if check:
        current = open(OUT, encoding="utf-8").read() if os.path.exists(OUT) else ""
        if current != text:
            print("item defaults table would change", file=sys.stderr)
            sys.exit(1)
        print("item defaults table is current")
        return
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(text)
    print("wrote", OUT)


if __name__ == "__main__":
    main()
