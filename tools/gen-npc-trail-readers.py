#!/usr/bin/env python3
"""Generate the NPC trail-reader table (plan 69, 7c part 3, step 1) from pristine source.

The trail side table (snapshot v4) holds oldPos/oldRot rows for the NPC types whose draw code reads them. This script
finds those readers in pristine Main.cs (`DrawNPCDirect`, and `DrawNPCDirect_Faeling` through its call site) and works
out, for each reader, which NPC types can reach it:

- the enclosing `if` / `else if` / `else` chains and `switch (type)` case groups are followed with their braces; a
  `type == N` atom (or `type == N || ...`) is evaluated per type, with Kleene logic: any other condition is unknown, so
  it cannot exclude a type;
- `rCurrentNPC.aiStyle == K` atoms are resolved from pristine NPC.cs `SetDefaults`, where each `aiStyle = K;` is reached
  by its own type conditions;
- a reader that no type condition restricts is an error (the table would be all types).

Output (written together, both from the same set):
- csharp/common/PortDiag/NpcTrailReaders.g.cs (the C# packer's set, SimHost.PackTrails);
- rust/crates/trs_present/src/npc_trail_readers.rs (the Rust side's set).

    tools/gen-npc-trail-readers.py           write both files
    tools/gen-npc-trail-readers.py --check   exit 1 if either file on disk differs
"""
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PRISTINE = os.path.join(os.path.dirname(ROOT), "terraria-reference", "decompiled-pristine", "Terraria")
MAIN_SRC = os.path.join(PRISTINE, "Main.cs")
NPC_SRC = os.path.join(PRISTINE, "NPC.cs")
CS_OUT = os.path.join(ROOT, "csharp", "common", "PortDiag", "NpcTrailReaders.g.cs")
RUST_OUT = os.path.join(ROOT, "rust", "crates", "trs_present", "src", "npc_trail_readers.rs")

DRAW_FIRST, DRAW_LAST = 22730, 26876      # DrawNPCDirect .. DrawNPCDirect_Faeling (1-based, inclusive)
FAELING_HEADER = "DrawNPCDirect_Faeling("
TYPE_NAMES = ("type", "rCurrentNPC.type", "npc.type")

T, F, U = True, False, None


# ---- three-valued boolean tree ----------------------------------------------------------------------------------

def k_and(items):
    out = T
    for x in items:
        if x is F:
            return F
        if x is U:
            out = U
    return out


def k_or(items):
    out = F
    for x in items:
        if x is T:
            return T
        if x is U:
            out = U
    return out


def k_not(x):
    return U if x is U else (not x)


def evaluate(node, t, aistyle):
    """Evaluate a condition tree for NPC type t. aistyle maps K to the set of types with aiStyle K (or None)."""
    kind = node[0]
    if kind == "and":
        return k_and([evaluate(c, t, aistyle) for c in node[1]])
    if kind == "or":
        return k_or([evaluate(c, t, aistyle) for c in node[1]])
    if kind == "not":
        return k_not(evaluate(node[1], t, aistyle))
    if kind == "const":
        return node[1]
    if kind == "cmp":
        _, op, left, right = node
        if left[0] == "num" and right[0] != "num":
            left, right = right, left
            op = {"<": ">", ">": "<", "<=": ">=", ">=": "<="}.get(op, op)
        if right[0] != "num":
            return U
        k = right[1]
        if left[0] == "type":
            ops = {"==": t == k, "!=": t != k, "<": t < k, ">": t > k, "<=": t <= k, ">=": t >= k}
            return ops[op]
        if left[0] == "aistyle":
            if op not in ("==", "!=") or aistyle is None or k not in aistyle:
                return U
            hit = t in aistyle[k]
            return hit if op == "==" else not hit
        return U
    return U  # "bare" and anything else: unknown


# ---- condition text -> tree ---------------------------------------------------------------------------------------

TOKEN = re.compile(r"==|!=|<=|>=|&&|\|\||\d+(?:\.\d+)?f?|\w+|[()\[\]!<>+\-*/%.,?:]|\S")
CMP = ("==", "!=", "<", ">", "<=", ">=")


class ParseError(Exception):
    pass


def strip_casts(text):
    return re.sub(r"\((?:int|double|float|byte|short)\)", "", text)


def side_kind(text):
    text = text.replace(" ", "")
    if text in TYPE_NAMES:
        return ("type", None)
    if re.fullmatch(r"\d+", text):
        return ("num", int(text))
    if text == "rCurrentNPC.aiStyle":
        return ("aistyle", None)
    return ("other", None)


class CondParser:
    def __init__(self, text):
        self.toks = TOKEN.findall(strip_casts(text))
        self.pos = 0

    def peek(self):
        return self.toks[self.pos] if self.pos < len(self.toks) else None

    def take(self, want=None):
        tok = self.peek()
        if tok is None or (want is not None and tok != want):
            raise ParseError(f"expected {want} got {tok}")
        self.pos += 1
        return tok

    def parse(self):
        node = self.or_expr()
        if self.peek() is not None:
            raise ParseError("trailing " + self.peek())
        return node

    def or_expr(self):
        items = [self.and_expr()]
        while self.peek() == "||":
            self.take()
            items.append(self.and_expr())
        return items[0] if len(items) == 1 else ("or", items)

    def and_expr(self):
        items = [self.unary()]
        while self.peek() == "&&":
            self.take()
            items.append(self.unary())
        return items[0] if len(items) == 1 else ("and", items)

    def unary(self):
        if self.peek() == "!":
            self.take()
            return ("not", self.unary())
        if self.peek() == "(":
            save = self.pos
            try:
                self.take("(")
                node = self.or_expr()
                self.take(")")
                if self.peek() in CMP:
                    raise ParseError("comparison after group")
                return node
            except ParseError:
                self.pos = save
        return self.comparison()

    def side(self):
        out, depth = [], 0
        while True:
            tok = self.peek()
            if tok is None:
                break
            if depth == 0 and (tok in CMP or tok in ("&&", "||", ")", ",")):
                break
            if tok in ("(", "["):
                depth += 1
            elif tok in (")", "]"):
                depth -= 1
                if depth < 0:
                    break
            out.append(self.take())
        if not out:
            raise ParseError("empty side")
        return "".join(out)

    def comparison(self):
        left = self.side()
        if self.peek() in CMP:
            op = self.take()
            right = self.side()
            return ("cmp", op, side_kind(left), side_kind(right))
        return ("const", U)  # a bare boolean: unknown


def condition_tree(text):
    try:
        return CondParser(text).parse()
    except ParseError:
        return ("const", U)


# ---- brace and block scan ----------------------------------------------------------------------------------------

def clean(line):
    line = re.sub(r'"(?:\\.|[^"\\])*"', '""', line)
    line = re.sub(r"'(?:\\.|[^'\\])'", "''", line)
    line = re.sub(r"//.*$", "", line)
    return line


class Frame:
    def __init__(self, kind, guard, parent):
        self.kind = kind          # "block", "if", "switch", "function"
        self.guard = guard        # tree, or None for "no restriction"
        self.parent = parent
        self.chain = []           # if/else chains: conditions so far
        self.last_chain = None    # set when a child with an if chain closes
        self.subject = None       # switch: side kind of the subject
        self.group = None         # switch: labels of the current case group
        self.labels = []          # switch: all labels so far
        self.default_seen = False


def guard_of(stack):
    parts = []
    for fr in stack:
        if fr.kind == "switch":
            parts.append(("const", U) if fr.group is None else fr.group)
        elif fr.guard is not None:
            parts.append(fr.guard)
    return ("and", parts) if parts else ("const", T)


def scan_region(lines, first, last, fn_guards, collect, pattern=r"\boldPos\b|\boldRot\b"):
    """Walk the brace structure from line `first` to `last`. collect(line_no, text, stack) is called for each line
    that names oldPos or oldRot. fn_guards["faeling_call"] is set at the DrawNPCDirect_Faeling call site."""
    stack = []
    buf = ""        # the statement text since the last ';', '{', '}' or case label: the header of the next block
    for no in range(first, last + 1):
        s = clean(lines[no - 1]).strip()
        if not s:
            continue
        m = re.match(r"case\s+(-?\d+)\s*:\s*(.*)$", s)
        d = re.match(r"default\s*:\s*(.*)$", s)
        if m or d:
            if not stack or stack[-1].kind != "switch":
                raise SystemExit(f"line {no}: case label outside a switch")
            sw = stack[-1]
            if d:
                if sw.default_seen:
                    raise SystemExit(f"line {no}: second default")
                sw.default_seen = True
                sw.group = ("not", ("or", list(sw.all_labels))) if sw.all_labels else ("const", T)
                sw.prev_label = False
                s = d.group(1).strip()
            else:
                k = int(m.group(1))
                lab = ("cmp", "==", sw.subject, ("num", k))
                if sw.group is not None and sw.prev_label:
                    sw.group = ("or", [sw.group, lab])
                else:
                    sw.group = lab
                sw.labels.append(lab)
                sw.prev_label = True
                s = m.group(2).strip()
            buf = ""
            if not s:
                continue
        elif stack and stack[-1].kind == "switch":
            stack[-1].prev_label = False

        if re.search(pattern, s):
            collect(no, s, stack)
        if "DrawNPCDirect_Faeling(" in s and not s.startswith("private"):
            fn_guards["faeling_call"] = guard_of(stack)

        for ch in s + " ":
            if ch == "{":
                open_frame(stack, buf.strip(), fn_guards, lines, no)
                buf = ""
            elif ch == "}":
                if not stack:
                    raise SystemExit(f"line {no}: unbalanced brace")
                closed = stack.pop()
                if stack:
                    stack[-1].last_chain = closed.chain if closed.kind == "if" else None
                buf = ""
            elif ch == ";":
                buf = ""
            else:
                buf += ch
    if stack:
        raise SystemExit("unclosed block at end of region")


def switch_labels(lines, no, subject):
    """The case labels that are direct children of the switch body opened on line `no` (the line of its '{')."""
    depth, started, labels = 0, False, []
    for ln in range(no, len(lines) + 1):
        raw = clean(lines[ln - 1])
        if started and depth == 1:
            m = re.match(r"\s*case\s+(-?\d+)\s*:", raw)
            if m:
                labels.append(("cmp", "==", subject, ("num", int(m.group(1)))))
        for ch in raw:
            if ch == "{":
                depth += 1
                started = True
            elif ch == "}":
                depth -= 1
                if started and depth == 0:
                    return labels
    raise SystemExit(f"line {no}: switch body not closed")


def open_frame(stack, h, fn_guards, lines, no):
    parent = stack[-1] if stack else None
    if h.startswith("switch"):
        m = re.match(r"switch\s*\((.*)\)\s*$", h, re.S)
        fr = Frame("switch", None, parent)
        fr.subject = side_kind(m.group(1)) if m else ("other", None)
        fr.prev_label = False
        fr.all_labels = switch_labels(lines, no, fr.subject)
        stack.append(fr)
        return
    prev = parent.last_chain if parent is not None and parent.last_chain else []
    if h.startswith("else if"):
        cond = condition_tree(re.sub(r"^else\s+if\s*", "", h))
        fr = Frame("if", ("and", [("not", c) for c in prev] + [cond]), parent)
        fr.chain = prev + [cond]
    elif h == "else":
        fr = Frame("block", ("and", [("not", c) for c in prev]) if prev else None, parent)
    elif h.startswith("if"):
        cond = condition_tree(re.sub(r"^if\s*", "", h))
        fr = Frame("if", cond, parent)
        fr.chain = [cond]
    elif h.startswith("private") and FAELING_HEADER in h:
        fr = Frame("function", fn_guards.get("faeling_call"), parent)
    else:
        fr = Frame("block", None, parent)
    stack.append(fr)


def collect_types(lines):
    """Return (sorted types, per-reader report)."""
    type_count = int(re.search(r"npcFrameCount = new int\[(\d+)\]", "\n".join(lines)).group(1))
    aistyle = aistyle_types()
    readers = []
    fn_guards = {}

    def collect(no, s, stack):
        names = set(re.findall(r"(\w+(?:\.\w+)?)\.(?:oldPos|oldRot)\b", s))
        if names - {"rCurrentNPC"}:
            raise SystemExit(f"line {no}: reader of another NPC variable: {names}")
        if not names:
            return
        guard = guard_of(stack)
        readers.append((no, guard))

    # the Faeling body is scanned after the call site, so its call guard is known when its body is reached
    scan_region(lines, DRAW_FIRST, DRAW_LAST, fn_guards, collect)

    total = set()
    report = []
    for no, guard in readers:
        allowed = [t for t in range(type_count) if evaluate(guard, t, aistyle) is not F]
        if len(allowed) == type_count:
            raise SystemExit(f"line {no}: reader not restricted by any type condition")
        report.append((no, allowed))
        total.update(allowed)
    return sorted(total), report, len(readers)


def aistyle_types():
    """K -> set of types whose SetDefaults assigns aiStyle = K (pristine NPC.cs)."""
    lines = open(NPC_SRC, encoding="utf-8").read().split("\n")
    start = next(i + 1 for i, l in enumerate(lines) if "public void SetDefaults(int Type" in l)
    end = start
    depth = 0
    for i in range(start - 1, len(lines)):
        depth += clean(lines[i]).count("{") - clean(lines[i]).count("}")
        if depth == 0 and i > start:
            end = i + 1
            break
    assign = {}

    def collect(no, s, stack):
        k = int(re.match(r"aiStyle\s*=\s*(\d+)", s).group(1))
        assign.setdefault(k, []).append(guard_of(stack))

    scan_region(lines, start, end, {}, collect, pattern=r"^aiStyle\s*=\s*\d+\s*;")
    found = {}
    type_count = 697
    for k, guards in assign.items():
        types = set()
        for g in guards:
            types.update(t for t in range(type_count) if evaluate(g, t, None) is not F)
        found[k] = types
    return found


def render_cs(types):
    body = []
    for i in range(0, len(types), 12):
        body.append("\t\t" + ", ".join(str(t) for t in types[i:i + 12]) + ",")
    return "\n".join([
        "// GENERATED by tools/gen-npc-trail-readers.py from pristine Main.cs (DrawNPCDirect, DrawNPCDirect_Faeling)",
        "// and NPC.cs (SetDefaults). Do not edit by hand (plan 69, 7c part 3). The types whose draw reads oldPos or",
        "// oldRot: the snapshot's trail side table (SimHost.PackTrails) gives a row to each active NPC of these types.",
        "using System.Collections.Generic;",
        "",
        "namespace Terraria.PortDiag;",
        "",
        "internal static class NpcTrailReaders",
        "{",
        f"\t/// <summary>{len(types)} NPC types.</summary>",
        "\tinternal static readonly HashSet<int> Types = new HashSet<int>",
        "\t{",
    ] + body + [
        "\t};",
        "}",
        "",
    ])


def render_rust(types):
    lines = [
        "//! Generated by tools/gen-npc-trail-readers.py from pristine Main.cs (DrawNPCDirect, DrawNPCDirect_Faeling)",
        "//! and NPC.cs (SetDefaults). Do not edit. The NPC types whose draw reads `oldPos` or `oldRot` (plan 69,",
        "//! 7c part 3); the same set as NpcTrailReaders.g.cs on the C# side.",
        "",
        f"pub const NPC_TRAIL_READER_COUNT: usize = {len(types)};",
        "",
        f"pub const NPC_TRAIL_READER_TYPES: [u16; {len(types)}] = [",
    ]
    for i in range(0, len(types), 16):
        lines.append("    " + ", ".join(str(t) for t in types[i:i + 16]) + ",")
    lines += [
        "];",
        "",
        "/// True when the draw code of NPC type `npc_type` reads its trail (`oldPos` / `oldRot`).",
        "pub fn is_trail_reader(npc_type: i32) -> bool {",
        "    usize::try_from(npc_type).is_ok_and(|t| t <= u16::MAX as usize) && NPC_TRAIL_READER_TYPES.contains(&(npc_type as u16))",
        "}",
        "",
        "#[cfg(test)]",
        "mod tests {",
        "    use super::*;",
        "",
        "    #[test]",
        "    fn known_readers_and_non_readers() {",
        "        assert!(is_trail_reader(402)); // switch case, a trail of 36",
        "        assert!(is_trail_reader(677)); // Faeling, drawn by DrawNPCDirect_Faeling",
        "        assert!(is_trail_reader(473)); // aiStyle 87 (SetDefaults), read by the aiStyle 87 branch",
        "        assert!(!is_trail_reader(472)); // aiStyle 86: its draw reads no trail",
        "        assert!(!is_trail_reader(1)); // blue slime",
        "        assert!(!is_trail_reader(-1));",
        "    }",
        "}",
        "",
    ]
    return "\n".join(lines)


def main():
    lines = open(MAIN_SRC, encoding="utf-8").read().split("\n")
    types, report, nreaders = collect_types(lines)
    out_cs = render_cs(types)
    out_rs = render_rust(types)
    if "--check" in sys.argv:
        bad = []
        for path, text in ((CS_OUT, out_cs), (RUST_OUT, out_rs)):
            on_disk = open(path, encoding="utf-8").read() if os.path.exists(path) else ""
            if on_disk != text:
                bad.append(path)
        if bad:
            print("differs: " + ", ".join(bad))
            sys.exit(1)
        print(f"up to date: {len(types)} types from {nreaders} readers")
        return
    with open(CS_OUT, "w", encoding="utf-8") as f:
        f.write(out_cs)
    with open(RUST_OUT, "w", encoding="utf-8") as f:
        f.write(out_rs)
    print(f"wrote {len(types)} types from {nreaders} readers: {CS_OUT}, {RUST_OUT}")


if __name__ == "__main__":
    main()
