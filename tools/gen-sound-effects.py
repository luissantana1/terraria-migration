#!/usr/bin/env python3
"""Generate rust/crates/trs_client/src/sound_effects_gen.rs: the sound calls of the effect handlers (plan 70, 8h9b).

The simulation defers presentation work as effect rows (`terraria_rs/src/sim/effect.rs`); the managed host plays each row
through a C# handler (`csharp/common/PortDiag/SimEffects*.cs`). When such a handler plays a sound, the client has to ask
for the same sound. This script reads the handlers (plain file reads, no game run) and lists every `SoundEngine.PlaySound`,
`PlayTrackedSound` and `PlayTrackedLoopedSound` call that an effect row can reach, with:
  - the effect it belongs to: source (`FX_*`), command kind and the id range (`c.Ints[0]`, the dispatch id of the family);
  - the conditions on the row that guard it (`c.Ints[k] != 0`, `(c.Ints[k] & m) != 0`, `npc.type == N`, ...), including the
    negated conditions of the earlier branches of an `if / else if / else` chain;
  - the call itself with its arguments in a small expression language (constants, `c.Ints[k]`, `c.Floats[k]`, the entity's
    `position`, `Center`, `Bottom`, `MountedCenter`, `SoundID.Name`) and C#'s defaults filled in.
A call whose arguments or guards fall outside that language (a local variable, a ternary, a loop, a field read, a call into
the pristine game code) is emitted as a MANUAL entry with the reason; `sound_effects.rs` plays those with hand-written code.
A handler that reaches a sound only through a pristine game method (`p.PlayHurtSound()`) is listed in `INDIRECT`.

Which handlers count (the scopes) and which ids an effect can carry are read from the Rust side where it is written there:
`PRESENTATION_IDS`, `KILL_VISUAL_RECIPES` (`projectile/presentation_ids.rs`) and `PLAYER_PRESENTATION_CALLS` (`player.rs`).

    tools/gen-sound-effects.py            write the file (byte-equal on rerun)
    tools/gen-sound-effects.py --check    re-derive everything from the C# and exit 1 if the file on disk differs
    tools/gen-sound-effects.py --list     print the sites, the manual ones with their reason (no file written)
"""
import glob
import hashlib
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
PD = os.path.join(ROOT, "csharp", "common", "PortDiag")
RS = os.path.join(ROOT, "rust", "crates", "terraria_rs", "src")
OUT = os.path.join(ROOT, "rust", "crates", "trs_client", "src", "sound_effects_gen.rs")
IDS_GEN = os.path.join(ROOT, "rust", "crates", "trs_audio", "src", "ids_gen.rs")

FX_PLAYER, FX_NPC, FX_PROJECTILE, FX_ITEM, FX_WORLD, FX_PROJECTILE_KILL, FX_PROJECTILE_SCHEDULER = 0, 1, 2, 3, 4, 5, 6
K_PRESENTATION = 11
K_CALL = 20
SRC_NAMES = {0: "FX_PLAYER", 1: "FX_NPC", 2: "FX_PROJECTILE", 3: "FX_ITEM", 5: "FX_PROJECTILE_KILL", 6: "FX_PROJECTILE_SCHEDULER"}


class Manual(Exception):
    """The text is outside the language the table can hold."""


# ------------------------------------------------------------------------------------------------ the C# scanner

def strip(text):
    """Comments and the inside of string and char literals blanked, newlines kept (so positions keep their lines)."""
    out = []
    i, n = 0, len(text)
    while i < n:
        c = text[i]
        if text.startswith("//", i):
            while i < n and text[i] != "\n":
                out.append(" ")
                i += 1
        elif text.startswith("/*", i):
            j = text.find("*/", i + 2)
            j = n if j < 0 else j + 2
            out.append("".join(ch if ch == "\n" else " " for ch in text[i:j]))
            i = j
        elif c == '"':
            j = i + 1
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            out.append('"' + " " * (j - i - 1) + '"')
            i = j + 1
        elif c == "'":
            j = i + 1
            while j < n and text[j] != "'":
                j += 2 if text[j] == "\\" else 1
            out.append("'" + " " * (j - i - 1) + "'")
            i = j + 1
        else:
            out.append(c)
            i += 1
    return "".join(out)


CALL = re.compile(r"(?:Terraria\.Audio\.)?SoundEngine\.(PlaySound|PlayTrackedSound|PlayTrackedLoopedSound)\s*\(")
LABEL = re.compile(r"^\s*(?:case\s+(.+?)|default)\s*$", re.S)
IDGATE = re.compile(r"^if\s*\(\s*(?:c|command|cmd)(?:->|\.)Ints\[0\]\s*!=\s*([\w\.]+)\s*\)\s*return$")
IDGATE_RANGE = re.compile(r"^if\s*\(\s*(?:c|command|cmd)(?:->|\.)Ints\[0\]\s*<\s*([\w\.]+)\s*\|\|\s*(?:c|command|cmd)(?:->|\.)Ints\[0\]\s*>\s*([\w\.]+)\s*\)\s*return$")
ALIAS = re.compile(r"^(?:int|float|Vector2|bool|var)\s+(\w+)\s*=\s*(.+)$", re.S)


def balanced(text, i):
    depth = 0
    for j in range(i, len(text)):
        if text[j] == "(":
            depth += 1
        elif text[j] == ")":
            depth -= 1
            if depth == 0:
                return j
    raise ValueError("unbalanced parentheses")


def split_top(s, sep=","):
    out, depth, cur = [], 0, ""
    for ch in s:
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
        if ch == sep and depth == 0:
            out.append(cur.strip())
            cur = ""
        else:
            cur += ch
    if cur.strip():
        out.append(cur.strip())
    return out


def norm(s):
    return " ".join(s.split())


def scan_file(path, helper_names):
    """Sound calls and helper calls of one file, each with its context (the stack of open blocks)."""
    raw = open(path, encoding="utf-8-sig").read()
    text = strip(raw)
    line_of = lambda pos: text.count("\n", 0, pos) + 1
    stack = [{"head": "", "cases": [], "fresh": False, "idgate": None, "aliases": {}, "chain": [], "prevchain": None}]
    stmt_start = 0
    events = []
    i, n = 0, len(text)
    helper_re = re.compile(r"\b(" + "|".join(sorted(helper_names, key=len, reverse=True)) + r")\s*\(") if helper_names else None
    consts = []
    while i < n:
        c = text[i]
        if c in "ST":
            m = CALL.match(text, i)
            if m and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] in "_.")):
                open_i = m.end() - 1
                close_i = balanced(text, open_i)
                events.append(dict(kind="sound", file=os.path.basename(path), line=line_of(i), fn=m.group(1),
                                   args=split_top(text[open_i + 1:close_i]), prefix=norm(text[stmt_start:i]),
                                   prechain=list(stack[-1]["chain"]), stack=snapshot(stack)))
                i = close_i + 1
                continue
        if helper_re is not None and (c.isalpha() or c == "_"):
            m = helper_re.match(text, i)
            if m and (i == 0 or not (text[i - 1].isalnum() or text[i - 1] in "_.")) and not re.match(r"\s*(static|private|internal|public|void|bool|int)\b", text[stmt_start:i]):
                open_i = m.end() - 1
                close_i = balanced(text, open_i)
                events.append(dict(kind="call", file=os.path.basename(path), line=line_of(i), name=m.group(1),
                                   args=split_top(text[open_i + 1:close_i]), prefix=norm(text[stmt_start:i]),
                                   prechain=list(stack[-1]["chain"]), stack=snapshot(stack)))
                i = m.end()
                continue
        if c == "{":
            head = norm(text[stmt_start:i])
            prev = None
            if re.match(r"^(else\s+if|else)\b", head):
                prev = stack[-1]["chain"][:]
            stack.append({"head": head, "cases": [], "fresh": False, "idgate": None, "aliases": {}, "chain": [], "prevchain": prev})
            stmt_start = i + 1
        elif c == "}":
            if len(stack) > 1:
                done = stack.pop()
                par = stack[-1]
                if re.match(r"^if\b", done["head"]):
                    par["chain"] = [done["head"]]
                elif re.match(r"^else\s+if\b", done["head"]):
                    par["chain"] = (done["prevchain"] or []) + [done["head"]]
                else:
                    par["chain"] = []
                par["fresh"] = False
            stmt_start = i + 1
        elif c == ";":
            st = norm(text[stmt_start:i])
            fr = stack[-1]
            mg = IDGATE.match(st)
            if mg:
                fr["idgate"] = ("ne", mg.group(1))
            mg = IDGATE_RANGE.match(st)
            if mg:
                fr["idgate"] = ("range", mg.group(1), mg.group(2))
            ma = ALIAS.match(st)
            if ma:
                # `int x = A, y = B;` declares several
                decl = re.sub(r"^(?:int|float|Vector2|bool|var)\s+", "", st)
                for part in split_top(decl):
                    mp = re.match(r"^(\w+)\s*=\s*(.+)$", part, re.S)
                    if mp:
                        fr["aliases"][mp.group(1)] = mp.group(2)
            mi = re.match(r"^(else\s+)?if\s*\(", st)
            if mi:
                oi = st.index("(")
                head = st[:balanced(st, oi) + 1]
                fr["chain"] = ([] if not mi.group(1) else list(fr["chain"])) + [head]
            elif not re.match(r"^else\b", st):
                fr["chain"] = []
            stmt_start = i + 1
            fr["fresh"] = False
        elif c == ":" and not text.startswith("::", i):
            s = text[stmt_start:i]
            lm = LABEL.match(s)
            if lm and "?" not in s:
                fr = stack[-1]
                lab = "default" if s.strip() == "default" else norm(lm.group(1))
                if not fr["fresh"]:
                    fr["cases"] = []
                fr["cases"].append(lab)
                fr["fresh"] = True
                stmt_start = i + 1
        i += 1
    return events


def snapshot(stack):
    return [dict(head=f["head"], cases=list(f["cases"]), idgate=f["idgate"], aliases=dict(f["aliases"]),
                 prevchain=list(f["prevchain"]) if f["prevchain"] else None) for f in stack]


def is_method(head):
    h = head.strip()
    if not h.endswith(")") or "(" not in h:
        return False
    first = re.split(r"\s|\(", h)[0]
    if first in ("if", "for", "foreach", "while", "switch", "using", "lock", "catch", "else", "fixed", "unsafe", "return", "new"):
        return False
    return not re.match(r"^(else\s+)?if\b", h)


def method_of(stack):
    for fr in reversed(stack):
        if is_method(fr["head"]):
            m = re.search(r"(\w+)\s*\(", fr["head"])
            return m.group(1)
    return None


# ------------------------------------------------------------------------------------------------ constants

def collect_consts():
    """`const int A = 1, B = 2;` and `static readonly int`, by bare name and by `Class.Name`; ambiguous bare names dropped."""
    vals, seen = {}, {}
    for path in sorted(glob.glob(PD + "/*.cs")):
        text = strip(open(path, encoding="utf-8-sig").read())
        classes = [(m.start(), m.group(1)) for m in re.finditer(r"\b(?:class|struct)\s+(\w+)", text)]
        for m in re.finditer(r"\bconst\s+(?:int|ushort|short|byte|uint)\s+([^;]+);", text):
            cls = None
            for pos, name in classes:
                if pos < m.start():
                    cls = name
            for part in split_top(m.group(1)):
                mp = re.match(r"^(\w+)\s*=\s*(-?\d+|0x[0-9a-fA-F]+)$", part)
                if not mp:
                    continue
                v = int(mp.group(2), 0)
                for key in ([mp.group(1)] + ([cls + "." + mp.group(1)] if cls else [])):
                    if key in vals and vals[key] != v:
                        seen[key] = True
                    vals[key] = v
    for k in seen:
        vals.pop(k, None)
    return vals


CONSTS = collect_consts()


def const_int(s):
    s = s.strip()
    if re.fullmatch(r"-?\d+", s):
        return int(s)
    if s in CONSTS:
        return CONSTS[s]
    last = s.split(".")[-1]
    if "." in s and last in CONSTS and ("." not in s.rsplit(".", 1)[0] or True):
        # `SlotCall.CoinState` style: try the qualified name first (done above), then the bare name
        return CONSTS[last]
    raise Manual("unresolved constant " + s)


# ------------------------------------------------------------------------------------------------ expressions

ENT = r"(npc|p|projectile|me)"
CMD = r"(?:c|command|cmd)(?:->|\.)"


def subst(expr, aliases):
    return tidy(subst0(expr, aliases))


def subst0(expr, aliases):
    """Replaces local aliases (`position`, `sound`, `x`) by their text, innermost scope last wins."""
    for _ in range(4):
        changed = False
        for name, val in aliases.items():
            new = re.sub(r"(?<![\w\.])" + re.escape(name) + r"(?!\w)", "(" + val + ")", expr)
            if new != expr:
                expr = new
                changed = True
        if not changed:
            break
    return expr


def tidy(e):
    return re.sub(r"\((" + CMD + r"(?:Ints|Floats)\[\d\])\)", r"\1", e)


def unparen(s):
    s = s.strip()
    while s.startswith("(") and s.endswith(")"):
        depth = 0
        ok = True
        for k, ch in enumerate(s):
            if ch == "(":
                depth += 1
            elif ch == ")":
                depth -= 1
                if depth == 0 and k != len(s) - 1:
                    ok = False
                    break
        if not ok:
            break
        s = s[1:-1].strip()
    return s


def parse_pt(e):
    """A Vector2 expression -> a Rust `Pt`."""
    e = unparen(e)
    m = re.fullmatch(ENT + r"\.(position|Center|Bottom|MountedCenter)", e)
    if m:
        return {"position": "Pt::Position", "Center": "Pt::Center", "Bottom": "Pt::Bottom", "MountedCenter": "Pt::MountedCenter"}[m.group(2)]
    m = re.fullmatch(r"new\s+Vector2\(\s*" + CMD + r"Floats\[(\d)\]\s*,\s*" + CMD + r"Floats\[(\d)\]\s*\)", e)
    if m:
        return "Pt::Floats(%s, %s)" % (m.group(1), m.group(2))
    raise Manual("point " + e)


def parse_num(e, want):
    """An int or float expression -> a Rust `A`. `want` is 'i' or 'f' (the parameter's C# type)."""
    e = unparen(e)
    if re.fullmatch(r"-?\d+", e):
        return "A::I(%s)" % e if want == "i" else "A::F(%s.0)" % e
    m = re.fullmatch(r"(-?\d*\.?\d+)f", e)
    if m:
        if want == "i":
            raise Manual("float literal for an int " + e)
        v = m.group(1).replace("-.", "-0.")
        if v.startswith("."):
            v = "0" + v
        return "A::F(%s)" % (v if "." in v else v + ".0")
    m = re.fullmatch(CMD + r"Ints\[(\d)\]", e)
    if m:
        return ("A::CI(%s)" if want == "i" else "A::CIf(%s)") % m.group(1)
    m = re.fullmatch(CMD + r"Floats\[(\d)\]", e)
    if m:
        if want == "i":
            raise Manual("float for an int " + e)
        return "A::CF(%s)" % m.group(1)
    m = re.fullmatch(r"\(int\)\s*" + CMD + r"Floats\[(\d)\]", e)
    if m:
        return "A::CFi(%s)" % m.group(1)
    m = re.fullmatch(r"\(int\)\s*\(new\s+Vector2\(\s*" + CMD + r"Floats\[(\d)\]\s*,\s*" + CMD + r"Floats\[(\d)\]\s*\)\)\.([XY])", e)
    if m:
        return "A::CFi(%s)" % (m.group(1) if m.group(3) == "X" else m.group(2))
    m = re.fullmatch(r"(\(int\)\s*)?" + ENT + r"\.(position|Center|Bottom|MountedCenter)\.([XY])", e)
    if m:
        pt = {"position": "Pt::Position", "Center": "Pt::Center", "Bottom": "Pt::Bottom", "MountedCenter": "Pt::MountedCenter"}[m.group(3)]
        ax = "Axis::X" if m.group(4) == "X" else "Axis::Y"
        if m.group(1):
            return "A::PosI(%s, %s)" % (pt, ax)
        if want == "i":
            raise Manual("float point axis for an int " + e)
        return "A::PosF(%s, %s)" % (pt, ax)
    raise Manual("expression " + e)


def parse_sty(e):
    e = unparen(e)
    m = re.fullmatch(r"(?:Terraria\.ID\.)?SoundID\.(\w+)", e)
    if m:
        return m.group(1)
    raise Manual("style " + e)


def is_pt(e):
    try:
        parse_pt(e)
        return True
    except Manual:
        return False


def parse_call(fn, args, aliases):
    args = [subst(a, aliases) for a in args]
    if any(re.match(r"^\w+\s*:", a) for a in args):
        raise Manual("named argument")
    if fn == "PlayTrackedLoopedSound":
        raise Manual("looped tracked sound with a condition")
    first = unparen(args[0])
    styleish = re.search(r"SoundID\.", first) is not None
    if not styleish and not re.fullmatch(r"-?\d+|.*Ints\[\d\].*", first):
        # a variable or a field (`npc.HitSound`, `style`): the style is computed
        raise Manual("style or type " + first)
    if fn == "PlayTrackedSound":
        sty = parse_sty(args[0])
        if len(args) == 1:
            return "Call::Tracked { style: \"%s\", pos: None }" % sty
        if len(args) == 2:
            return "Call::Tracked { style: \"%s\", pos: Some(%s) }" % (sty, parse_pt(args[1]))
        raise Manual("tracked overrides")
    if styleish:
        sty = parse_sty(args[0])
        rest = args[1:]
        if rest and is_pt(rest[0]):
            pt = parse_pt(rest[0])
            x, y = "A::PtI(%s, Axis::X)" % pt, "A::PtI(%s, Axis::Y)" % pt
            tail = rest[1:]
        elif len(rest) >= 2 and not is_float_lit(rest[0]) and not is_float_lit(rest[1]):
            x, y = parse_num(rest[0], "i"), parse_num(rest[1], "i")
            tail = rest[2:]
        elif not rest:
            x, y, tail = "A::I(-1)", "A::I(-1)", []
        else:
            raise Manual("style call shape " + ", ".join(args))
        if not rest or (not is_pt(rest[0]) and len(rest) < 2):
            pass
        pitch = parse_num(tail[0], "f") if len(tail) > 0 else "A::F(0.0)"
        vol = parse_num(tail[1], "f") if len(tail) > 1 else "A::F(1.0)"
        if len(tail) > 2:
            raise Manual("too many arguments")
        return "Call::Style { style: \"%s\", x: %s, y: %s, pitch: %s, volume: %s }" % (sty, x, y, pitch, vol)
    # PlaySound(int type, ...)
    ty = parse_num(args[0], "i")
    rest = args[1:]
    if rest and is_pt(rest[0]):
        pt = parse_pt(rest[0])
        x, y = "A::PtI(%s, Axis::X)" % pt, "A::PtI(%s, Axis::Y)" % pt
        style = parse_num(rest[1], "i") if len(rest) > 1 else "A::I(1)"
        pitch = parse_num(rest[2], "f") if len(rest) > 2 else "A::F(0.0)"
        vol = "A::F(1.0)"
        if len(rest) > 3:
            raise Manual("too many arguments")
    else:
        x = parse_num(rest[0], "i") if len(rest) > 0 else "A::I(-1)"
        y = parse_num(rest[1], "i") if len(rest) > 1 else "A::I(-1)"
        style = parse_num(rest[2], "i") if len(rest) > 2 else "A::I(1)"
        vol = parse_num(rest[3], "f") if len(rest) > 3 else "A::F(1.0)"
        pitch = parse_num(rest[4], "f") if len(rest) > 4 else "A::F(0.0)"
        if len(rest) > 5:
            raise Manual("too many arguments")
    return "Call::Legacy { ty: %s, x: %s, y: %s, style: %s, volume: %s, pitch: %s }" % (ty, x, y, style, vol, pitch)


def is_float_lit(s):
    return re.fullmatch(r"-?\d*\.?\d+f", s.strip()) is not None


# ------------------------------------------------------------------------------------------------ conditions
# A condition term is ("id", lo, hi) (the dispatch id, c.Ints[0] when the scope says so) or a Rust `Test` string; each may be
# negated. A chain is a conjunction of terms.

def parse_atom(e, idk):
    """One `&&`-free term -> list of alternatives (an OR), each alternative a (kind, payload) tuple, or Manual."""
    e = unparen(e)
    neg = False
    while e.startswith("!"):
        neg = not neg
        e = unparen(e[1:])
    alts = []
    for part in split_top(e, "|") if "||" in e else [e]:
        pass
    if "||" in e:
        terms = [t for t in re.split(r"\|\|", e)]
        out = []
        for t in terms:
            a = parse_atom(t, idk)
            if a[1]:
                raise Manual("negated term inside ||")
            if len(a[0]) != 1:
                raise Manual("nested || in ||")
            out.append(a[0][0])
        kinds = {o[0] for o in out}
        if len(kinds) != 1:
            raise Manual("mixed || " + e)
        return (out, neg)
    m = re.fullmatch(CMD + r"Ints\[(\d)\]\s*(==|!=)\s*([\w\.\-]+)", e)
    if m:
        k, op, v = int(m.group(1)), m.group(2), const_int(m.group(3))
        t = ("id", v, v) if (k == 0 and idk) else ("test", "Test::IntEq(%d, %d)" % (k, v))
        return ([t], neg != (op == "!="))
    m = re.fullmatch(r"\(\s*" + CMD + r"Ints\[(\d)\]\s*&\s*([\w\.]+)\s*\)\s*(==|!=)\s*0", e)
    if m:
        k, mask, op = int(m.group(1)), const_int(m.group(2)), m.group(3)
        return ([("test", "Test::IntBit(%d, %d)" % (k, mask))], neg != (op == "=="))
    m = re.fullmatch(CMD + r"Ints\[(\d)\]\s*(>=|<=|>|<)\s*([\w\.\-]+)", e)
    if m:
        k, op, v = int(m.group(1)), m.group(2), const_int(m.group(3))
        if k == 0 and idk:
            lo, hi = {">=": (v, 2 ** 31 - 1), ">": (v + 1, 2 ** 31 - 1), "<=": (-2 ** 31, v), "<": (-2 ** 31, v - 1)}[op]
            return ([("id", lo, hi)], neg)
        return ([("test", "Test::IntCmp(%d, %s, %d)" % (k, {">=": "Cmp::Ge", "<=": "Cmp::Le", ">": "Cmp::Gt", "<": "Cmp::Lt"}[op], v))], neg)
    m = re.fullmatch(CMD + r"Ints\[(\d)\]", e)
    if m:
        return ([("test", "Test::IntNe(%s, 0)" % m.group(1))], neg)
    m = re.fullmatch(r"(?:" + ENT + r"\.)?type\s*==\s*([\w\.\-]+)", e)
    if m:
        return ([("type", const_int(m.group(2)))], neg)
    m = re.fullmatch(r"(?:" + ENT + r"\.)?type\s*!=\s*([\w\.\-]+)", e)
    if m:
        return ([("type", const_int(m.group(2)))], not neg)
    m = re.fullmatch(ENT + r"\.ai\[(\d)\]\s*==\s*(-?\d+)f", e)
    if m:
        return ([("test", "Test::AiEq(%s, %s.0)" % (m.group(2), m.group(3)))], neg)
    raise Manual("condition " + e)


def combine_or(alts):
    if len(alts) == 1:
        return alts
    kinds = {a[0] for a in alts}
    if kinds == {"id"}:
        return [("id", a[1], a[2]) for a in alts]
    if kinds == {"type"}:
        return [("type", a[1]) for a in alts]
    raise Manual("|| of tests")


def cond_terms(cond, idk, aliases):
    """`a && b && c` -> list of (alternatives, negated)."""
    cond = subst(cond, aliases)
    cond = unparen(cond)
    terms = split_top(cond, "&") if False else re.split(r"&&", cond)
    out = []
    for t in terms:
        alts, neg = parse_atom(t, idk)
        out.append((alts, neg))
    return out


def head_cond(head):
    """`if (X)` / `else if (X)` / `if(X)` -> X, else None."""
    m = re.match(r"^(?:else\s+)?if\s*\(", head)
    if not m:
        return None
    open_i = head.index("(", m.start())
    close_i = balanced(head, open_i)
    return head[open_i + 1:close_i]


class Ctx:
    def __init__(self):
        self.ids = None       # list of (lo, hi) or None
        self.neg_ids = []     # negated id ranges (complement), unused when ids is set
        self.types = []       # list of (alternatives, negated)
        self.tests = []       # list of (rust test, negated)
        self.kinds = None


def build_conditions(ev, idk, aliases):
    """Walks the context of an event: returns (ids, types_conds, tests) or raises Manual."""
    stack = ev["stack"]
    ids = None
    pos_id_sets = []
    negs = []
    tests = []   # (test string, negated)
    types = []   # (list of type ints, negated)
    manual_why = None

    def add_term(alts, neg):
        nonlocal ids
        alts = combine_or(alts)
        kind = alts[0][0]
        if kind == "id":
            if neg:
                negs.append([(a[1], a[2]) for a in alts])
            else:
                pos_id_sets.append([(a[1], a[2]) for a in alts])
        elif kind == "type":
            types.append(([a[1] for a in alts], neg))
        else:
            if len(alts) != 1:
                raise Manual("|| of tests")
            tests.append((alts[0][1], neg))

    def add_cond_text(cond, negate_all=False):
        terms = cond_terms(cond, idk, aliases)
        if negate_all:
            if len(terms) != 1:
                raise Manual("negation of a conjunction")
            alts, neg = terms[0]
            add_term(alts, not neg)
        else:
            for alts, neg in terms:
                add_term(alts, neg)

    def neg_prior(pc):
        terms = cond_terms(pc, idk, aliases)
        if idk and all(all(a[0] == "id" for a in alts) for alts, _ in terms):
            return  # an earlier id branch: ids are exclusive, the positive id of this branch says it all
        add_cond_text(pc, negate_all=True)

    for fr in stack:
        head = fr["head"]
        hc = head_cond(head)
        if re.match(r"^(for|foreach|while)\b", head):
            raise Manual("inside a loop")
        if re.match(r"^switch\b", head):
            sw = head[head.index("(") + 1:head.rindex(")")]
            sw = subst(sw, aliases)
            m = re.fullmatch(r"\s*\(?" + CMD + r"Ints\[(\d)\]\)?\s*", sw)
            if fr["cases"] and m:
                k = int(m.group(1))
                labs = fr["cases"]
                if "default" in labs:
                    raise Manual("default arm of a switch on the id")
                if k == 0 and idk:
                    pos_id_sets.append([(const_int(l), const_int(l)) for l in labs])
                else:
                    alts = [("test", "Test::IntEq(%d, %d)" % (k, const_int(l))) for l in labs]
                    if len(alts) == 1:
                        tests.append((alts[0][1], False))
                    else:
                        tests.append(("Test::IntIn(%d, &[%s])" % (k, ", ".join(str(const_int(l)) for l in labs)), False))
            elif fr["cases"] and re.fullmatch(r"\s*" + CMD + r"Kind\s*", sw):
                pass  # the kind is the scope's
            elif fr["cases"] and re.fullmatch(r"\s*(id|a0)\s*", sw) and idk:
                labs = fr["cases"]
                if "default" in labs:
                    raise Manual("default arm of a switch on the id")
                pos_id_sets.append([(const_int(l), const_int(l)) for l in labs])
            elif fr["cases"]:
                raise Manual("switch on " + sw.strip())
        if hc is not None:
            if fr["prevchain"]:
                for ph in fr["prevchain"]:
                    neg_prior(head_cond(ph))
            add_cond_text(hc)
        elif re.match(r"^else\b", head):
            if not fr["prevchain"]:
                raise Manual("else without a known if chain")
            for ph in fr["prevchain"]:
                neg_prior(head_cond(ph))
        if fr["idgate"] and idk:
            g = fr["idgate"]
            if g[0] == "ne":
                v = const_int(g[1])
                pos_id_sets.append([(v, v)])
            else:
                lo, hi = const_int(g[1]), const_int(g[2])
                pos_id_sets.append([(lo, hi)])
    # the statement prefix: `if (...)`, `else if (...)`, `else`
    pre = ev["prefix"]
    pre_conds = []
    mpre = re.match(r"^(?:else\s+)?if\s*\(", pre)
    if mpre:
        open_i = pre.index("(")
        close_i = balanced(pre, open_i)
        rest = pre[close_i + 1:].strip()
        if rest and not re.fullmatch(r"(?:\{)?", rest):
            raise Manual("statement prefix " + pre)
        if re.match(r"^else\b", pre):
            if not ev["prechain"]:
                raise Manual("braceless else if without its chain")
            for ph in ev["prechain"]:
                neg_prior(head_cond(ph))
        add_cond_text(pre[open_i + 1:close_i])
    elif re.match(r"^else\b", pre):
        if not ev["prechain"]:
            raise Manual("braceless else")
        for ph in ev["prechain"]:
            neg_prior(head_cond(ph))
    elif pre and not re.fullmatch(r"(?:[\w\.<>\[\]]+\s+)?[\w\.]+\s*=|\w[\w\.]*\s*=\s*\w+\(|.*=\s*", pre):
        if re.search(r"\b(for|while|foreach|switch)\b|\)$", pre):
            raise Manual("statement prefix " + pre)
    # ids
    for s in pos_id_sets:
        ids = s if ids is None else intersect(ids, s)
    if ids is None and negs:
        raise Manual("complement of ids")
    return ids, types, tests


def intersect(a, b):
    out = []
    for lo1, hi1 in a:
        for lo2, hi2 in b:
            lo, hi = max(lo1, lo2), min(hi1, hi2)
            if lo <= hi:
                out.append((lo, hi))
    return out


# ------------------------------------------------------------------------------------------------ scopes and the Rust side

def rust_consts(path):
    text = open(path).read()
    return {m.group(1): int(m.group(2)) for m in re.finditer(r"pub const (\w+): i32 = (-?\d+);", text)}


def rust_array(path, name):
    text = open(path).read()
    m = re.search(r"pub const " + name + r": \[[^\]]*\] = \[(.*?)\];", text, re.S)
    if not m:
        raise SystemExit("cannot find " + name + " in " + path)
    body = re.sub(r"//[^\n]*", "", m.group(1))
    return [t.strip() for t in body.replace("\n", " ").split(",") if t.strip()]


def load_rust_sets():
    pres = rust_array(os.path.join(RS, "projectile", "presentation_ids.rs"), "PRESENTATION_IDS")
    recipes = rust_array(os.path.join(RS, "projectile", "presentation_ids.rs"), "KILL_VISUAL_RECIPES")
    kill_kinds = rust_array(os.path.join(RS, "projectile", "presentation_ids.rs"), "KILL_KINDS")
    calls_names = rust_array(os.path.join(RS, "player.rs"), "PLAYER_PRESENTATION_CALLS")
    pc = rust_consts(os.path.join(RS, "player.rs"))
    calls = sorted(pc[n] for n in calls_names)
    return {"pres": {int(x) for x in pres}, "recipes": {int(x) for x in recipes}, "kill_kinds": {int(x) for x in kill_kinds}, "calls": set(calls)}


SETS = load_rust_sets()

# (file regex, method regex, source, kind, id_is_ints0, extra aliases)
SCOPES = [
    (r"^Npc.*\.cs$", r"^Presentation(Style|Unit)\d+$", FX_NPC, K_PRESENTATION, True, {}),
    (r"^Player.*\.cs$", r"^PresentationUnit\d+$", FX_PLAYER, K_PRESENTATION, True, {}),
    (r"^Player.*Calls\.cs$", r"^Execute\w*Call$", FX_PLAYER, K_CALL, True, {}),
    (r"^ItemCalls\.cs$", r"^WetEnter$", FX_ITEM, K_PRESENTATION, False, {"lava": "c.Ints[1] != 0", "honey": "c.Ints[2] != 0", "shimmer": "c.Ints[3] != 0"}),
    (r"^ItemCalls\.cs$", r"^WetExit$", FX_ITEM, K_PRESENTATION, False, {"lava": "c.Ints[1] != 0", "honey": "c.Ints[2] != 0", "shimmer": "c.Ints[3] != 0"}),
    (r"^ProjectileEffects\.g\.cs$", r"^PlayEffect$", FX_PROJECTILE, 3, True, {}),
    (r"^ProjectileBridge\.cs$", r"^ExecuteKillCommand$", FX_PROJECTILE_KILL, None, True, {}),
    (r"^ProjectileBridge\.cs$", r"^ExecuteSchedulerSound$", FX_PROJECTILE_SCHEDULER, 102, False, {"position": "new Vector2(command.Floats[0],command.Floats[1])", "sound": "command.Ints[0]"}),
    (r"^ProjectileBridge\.cs$", r"^ExecuteCollisionPresentation$", FX_PROJECTILE_SCHEDULER, 115, False, {}),
]

# Item ids of the wet presentations (`EffectWetEnter`, `EffectWetExit`, ItemCalls.cs 22).
FIXED_IDS = {("ItemCalls.cs", "WetEnter"): [(12, 12)], ("ItemCalls.cs", "WetExit"): [(13, 13)]}

# Handlers that reach a sound only through a pristine game method: (source, kind, id, what, where)
INDIRECT = [
    (FX_PLAYER, K_CALL, 738, "p.PlayHurtSound()", "PlayerHurtCalls.cs:260 -> pristine/Terraria/Player.cs 38955-39100"),
    (FX_PLAYER, K_CALL, 754, "p.PlayDeathSound()", "PlayerHurtCalls.cs:560 -> pristine/Terraria/Player.cs 39101-39133"),
]


def scope_for(fname, meth):
    for sc in SCOPES:
        if re.match(sc[0], fname) and re.match(sc[1], meth or ""):
            return sc
    return None


def family_ids(fname, meth):
    m = re.match(r"^NpcStyle(\d+)\.cs$", fname)
    if m and meth.startswith("PresentationStyle"):
        s = int(m.group(1))
        return [(s * 100, s * 100 + 99), (20000 + s * 1000, 20000 + s * 1000 + 999)]
    return None


def kind_of(ev, sc):
    if sc[3] is not None:
        return sc[3]
    kinds = None
    for fr in ev["stack"]:
        if re.match(r"^switch\s*\(\s*" + CMD + r"Kind\s*\)", fr["head"]) and fr["cases"]:
            kinds = [const_int(c) for c in fr["cases"]]
    if kinds is None or len(kinds) != 1:
        raise Manual("kill pump kind")
    return kinds[0]


def helper_methods(all_events):
    return {m for m in all_events}


# ------------------------------------------------------------------------------------------------ sites

class Site:
    def __init__(self):
        self.src = self.kind = None
        self.ids = []
        self.types = []
        self.tests = []
        self.call = None
        self.cs = ""
        self.text = ""
        self.manual = None
        self.via = None


def make_text(ev):
    return "%s(%s)" % (ev["fn"], ", ".join(norm(a) for a in ev["args"]))


def param_aliases(hev, call, caller_aliases):
    """The helper's parameters bound to the call's arguments (text), entity parameters left alone."""
    head = None
    for fr in hev["stack"]:
        if is_method(fr["head"]):
            head = fr["head"]
    if head is None:
        return {}
    params = split_top(head[head.index("(") + 1:head.rindex(")")])
    out = {}
    for prm, arg in zip(params, call["args"]):
        prm = re.sub(r"^(?:ref|out|in)\s+", "", prm.strip())
        mp = re.match(r"^([\w<>\[\]]+)\s+(\w+)(?:\s*=.*)?$", prm)
        if not mp:
            continue
        ty, name = mp.groups()
        if ty in ("Projectile", "NPC", "Player", "WorldItem", "Item", "NativeNpcCommand", "NativeProjectileKillCommand"):
            continue
        out[name] = subst(arg, caller_aliases)
    return out


def site_from(ev, sc, ids_override=None, extra_aliases=None, via=None, parent_ctx=None, kind_override=None):
    s = Site()
    s.src, s.kind_cfg = sc[2], sc[3]
    s.cs = "%s:%d" % (ev["file"], ev["line"])
    s.text = make_text(ev)
    s.via = via
    aliases = dict(extra_aliases or {})
    for fr in ev["stack"]:
        aliases.update(fr["aliases"])
    aliases.update(sc[5])
    idk = sc[4]
    meth = method_of(ev["stack"])
    try:
        s.kind = kind_override if kind_override is not None else kind_of(ev, sc)
        ids, types, tests = build_conditions(ev, idk, aliases)
        if parent_ctx is not None:
            pids, ptypes, ptests = parent_ctx
            if pids is not None:
                ids = pids if ids is None else intersect(ids, pids)
            types = types + ptypes
            tests = tests + ptests
        if ids is None and parent_ctx is None:
            ids = FIXED_IDS.get((ev["file"], meth)) or family_ids(ev["file"], meth) or ([] if not idk else None)
        if ids is None and idk:
            raise Manual("no id gate in the handler")
        s.ids = ids or []
        s.types = types
        s.tests = tests
        s.call = parse_call(ev["fn"], ev["args"], aliases)
    except Manual as e:
        s.manual = str(e)
        if s.kind is None:
            s.kind = sc[3] if sc[3] is not None else 0
        if not s.ids and parent_ctx is not None and parent_ctx[0]:
            s.ids = parent_ctx[0]
    return s


def split_ternary(s_, ev, sc, **kw):
    """`PlaySound(cond ? SoundID.A : SoundID.B, ...)` -> two sites, the condition and its negation (or None)."""
    try:
        first = ev["args"][0]
        parts = split_top(first.replace("?", ",", 1), ",") if "?" in first else None
        if not parts or len(parts) < 2:
            return None
        cond = first[:first.index("?")].strip()
        rest = first[first.index("?") + 1:]
        a, b = [t.strip() for t in rest.split(":", 1)]
        aliases = dict(kw.get("extra_aliases") or {})
        for fr in ev["stack"]:
            aliases.update(fr["aliases"])
        aliases.update(sc[5])
        terms = cond_terms(cond, False, aliases)
        if len(terms) != 1:
            return None
        alts, neg = terms[0]
        alts = combine_or(alts)
        out = []
        for sty, negate in ((a, False), (b, True)):
            ev2 = dict(ev)
            ev2["args"] = [sty] + ev["args"][1:]
            t = site_from(ev2, sc, **kw)
            if t.manual:
                return None
            t.cs = s_.cs
            t.text = s_.text
            n = neg != negate
            if alts[0][0] == "type":
                t.types = t.types + [([x[1] for x in alts], n)]
            elif alts[0][0] == "test" and len(alts) == 1:
                t.tests = t.tests + [(alts[0][1], n)]
            else:
                return None
            out.append(t)
        return out
    except (Manual, ValueError):
        return None


def filter_sites(sites):
    """Keeps the sites an effect row can reach (the Rust sets say which ids are deferred)."""
    out = []
    for s in sites:
        if s.src == FX_PROJECTILE and s.ids and not any(any(lo <= v <= hi for v in SETS["pres"]) for lo, hi in s.ids):
            continue
        if s.src == FX_PROJECTILE_KILL:
            if s.kind == 3 and s.ids and not any(any(lo <= v <= hi for v in SETS["recipes"]) for lo, hi in s.ids):
                continue
            if s.kind not in (3,) and s.kind not in SETS["kill_kinds"]:
                continue
            if s.kind == 3 and not s.ids and not s.manual:
                continue
        if s.src == FX_PLAYER and s.kind == K_CALL:
            if s.ids and not any(any(lo <= v <= hi for v in SETS["calls"]) for lo, hi in s.ids):
                continue
            if not s.ids:
                continue
        out.append(s)
    return out


def order_key(s):
    """The order in which the handler makes its calls: by the line of the call, or of the helper call that reaches it."""
    def fl(x):
        m = re.match(r"^([^:]+):(\d+)", x)
        return (m.group(1), int(m.group(2))) if m else (x, 0)
    if s.via:
        return fl(s.via) + fl(s.cs)
    return fl(s.cs) + ("", 0)


def all_sites():
    files = sorted(glob.glob(PD + "/*.cs"))
    # pass 1: which methods hold sound calls (helper candidates)
    first = {}
    for f in files:
        for ev in scan_file(f, set()):
            if ev["kind"] == "sound":
                first.setdefault((os.path.basename(f), method_of(ev["stack"])), []).append(ev)
    scoped = {k for k in first if scope_for(*k)}
    helper_keys = {k for k in first if not scope_for(*k)}
    helper_names = {k[1] for k in helper_keys if k[1]}
    sites = []
    direct_events = {}
    helper_calls = []   # (event, scope of the caller)
    for f in files:
        base = os.path.basename(f)
        evs = scan_file(f, helper_names)
        for ev in evs:
            meth = method_of(ev["stack"])
            sc = scope_for(base, meth)
            if ev["kind"] == "sound" and sc is not None:
                st = site_from(ev, sc)
                if st.manual and st.manual.startswith("style or type") or (st.manual or "").startswith("style "):
                    two = split_ternary(st, ev, sc)
                    if two:
                        sites.extend(two)
                        continue
                sites.append(st)
            elif ev["kind"] == "call" and sc is not None:
                helper_calls.append((ev, sc))
    # helpers: a call in a scoped handler reaches the helper's sound calls
    helper_events = {}
    for key, evs in first.items():
        if key in helper_keys:
            helper_events.setdefault(key[1], []).extend(evs)
    for call, sc in helper_calls:
        aliases = {}
        for fr in call["stack"]:
            aliases.update(fr["aliases"])
        aliases.update(sc[5])
        pctx = None
        pkind = None
        why = None
        try:
            pkind = kind_of(call, sc)
            ids, types, tests = build_conditions(call, sc[4], aliases)
            if ids is None:
                meth = method_of(call["stack"])
                ids = FIXED_IDS.get((call["file"], meth)) or family_ids(call["file"], meth)
                if ids is None and sc[4]:
                    raise Manual("no id gate in the caller")
            pctx = (ids, types, tests)
        except Manual as e:
            why = str(e)
        for hev in helper_events.get(call["name"], []):
            hsc = (sc[0], sc[1], sc[2], pkind if pkind is not None else sc[3], False, {})
            if why is None:
                kw = dict(extra_aliases=param_aliases(hev, call, aliases), via="%s:%d %s" % (call["file"], call["line"], call["name"]), parent_ctx=pctx, kind_override=pkind)
                s = site_from(hev, hsc, **kw)
                if s.manual and s.manual.startswith("style"):
                    two = split_ternary(s, hev, hsc, **kw)
                    if two:
                        sites.extend(two)
                        continue
            else:
                s = Site()
                s.src, s.kind = sc[2], sc[3] if sc[3] is not None else 0
                s.cs, s.text, s.manual = "%s:%d" % (hev["file"], hev["line"]), make_text(hev), "caller " + why
            sites.append(s)
    # the sites inside a helper that is itself a scope are already direct; indirect entries:
    for src, kind, id_, what, where in INDIRECT:
        s = Site()
        s.src, s.kind, s.ids = src, kind, [(id_, id_)]
        s.cs, s.text, s.manual = where, what, "pristine game method"
        sites.append(s)
    sites = filter_sites(sites)
    seen, uniq = set(), []
    for s in sites:
        key = repr((s.src, s.kind, s.ids, s.cs, s.text, s.types, s.tests, s.manual))
        if key not in seen:
            seen.add(key)
            uniq.append(s)
    sites = uniq
    sites.sort(key=lambda s: (s.src, s.kind, order_key(s), s.text))
    return sites


# ------------------------------------------------------------------------------------------------ output

def rust_ids(ids):
    return "&[" + ", ".join("(%d, %d)" % r for r in ids) + "]"


def rust_conds(s):
    parts = []
    for ts, neg in s.types:
        parts.append("Cond { test: Test::TypeIn(&[%s]), negate: %s }" % (", ".join(str(t) for t in ts), "true" if neg else "false"))
    for t, neg in s.tests:
        parts.append("Cond { test: %s, negate: %s }" % (t, "true" if neg else "false"))
    return "&[" + ", ".join(parts) + "]"


def rs_str(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def sound_names():
    text = open(IDS_GEN).read()
    return set(re.findall(r'name: "(\w+)"', text)) or set(re.findall(r'StyleDef::new\(\s*"(\w+)"', text))


def render(sites):
    names = sound_names()
    srcsha = hashlib.sha256()
    for f in sorted(glob.glob(PD + "/*.cs")):
        srcsha.update(open(f, "rb").read())
    lines = []
    w = lines.append
    w("//! GENERATED by `tools/gen-sound-effects.py` from the C# effect handlers in `csharp/common/PortDiag/` (source sha256 %s), plan 70 part 8h9b." % srcsha.hexdigest())
    w("//! Do not edit by hand: re-run the generator (`--check` re-derives everything from the C# and compares).")
    w("//!")
    w("//! One [`Site`] per sound call an effect row can reach: the effect (source, kind, id ranges), the conditions on the row,")
    w("//! and the call with C#'s defaults filled in. `manual` sites are the calls the table language cannot hold; `sound_effects.rs`")
    w("//! plays those with hand-written code. `cs` is the C# file and line of the call.")
    w("")
    w("use crate::sound_effects::{Axis, Call, Cmp, Cond, Pt, Site, Test, A};")
    w("")
    w("/// Effect sources (`terraria_rs::sim::effect::FX_*`).")
    for k, v in SRC_NAMES.items():
        w("pub const %s: u8 = %d;" % (v, k))
    w("")
    w("pub static SITES: &[Site] = &[")
    for s in sites:
        if s.manual:
            call = "Call::None"
        else:
            call = s.call
            m = re.findall(r'(?:style: )"(\w+)"', call)
            for n in m:
                if n not in names:
                    raise SystemExit("unknown SoundID name %s at %s" % (n, s.cs))
        w("    Site { src: %s, kind: %d, ids: %s, conds: %s, call: %s, cs: %s, text: %s, manual: %s }," % (
            SRC_NAMES[s.src], s.kind, rust_ids(s.ids), rust_conds(s), call, rs_str(s.cs), rs_str(s.text),
            ("Some(" + rs_str(s.manual) + ")") if s.manual else "None"))
    w("];")
    w("")
    return "\n".join(lines)


def main(argv):
    sites = all_sites()
    if "--list" in argv:
        for s in sites:
            print("%s k%d ids=%s %s %s %s%s" % (SRC_NAMES[s.src], s.kind, s.ids, s.cs, s.text, "MANUAL: " + s.manual if s.manual else s.call, " via " + s.via if s.via else ""))
        auto = sum(1 for s in sites if not s.manual)
        print("%d sites, %d generated, %d manual" % (len(sites), auto, len(sites) - auto))
        return 0
    text = render(sites)
    if "--check" in argv:
        try:
            cur = open(OUT).read()
        except OSError:
            cur = None
        if cur != text:
            print("sound_effects_gen.rs differs from what the C# gives; run tools/gen-sound-effects.py")
            return 1
        print("sound_effects_gen.rs matches (%d sites)" % len(sites))
        return 0
    with open(OUT, "w") as fh:
        fh.write(text)
    print("wrote %s (%d sites, %d manual)" % (OUT, len(sites), sum(1 for s in sites if s.manual)))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
