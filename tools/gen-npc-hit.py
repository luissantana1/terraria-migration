#!/usr/bin/env python3
"""Plan 72, 10b-10a: the coverage table of the native `NPC.HitEffect` (rust/crates/terraria_rs/src/npc_hit/coverage.rs).

`HitEffect` (pristine NPC.cs) is a run of independent top-level `if` / `else if` / `else` chains, one per NPC type or group; the last one's
`else` holds the long chain of 152 branches. Plan 72's "10b-10a measure and split" cuts it into eight parts (a1-a8) at branch boundaries
([`PARTS`] below). The native body runs for an NPC type only when every branch that can be reached for it is ported, so the parts can go native
one at a time. This tool parses the method's branch structure, reads each branch condition as a three-valued test on `type` (yes, no, maybe:
`type == N`, the comparisons, `NPCID.Sets.IsGoldCritter[type]` and `IsTownPet[type]` from NPCID.cs; any other test is maybe) and walks every type
0..NPCID.Count through the chains: a branch that can match needs its part; a branch that surely matches ends its chain; an `else` that is reached
needs its part. `Transform(N)` in a reached branch adds N to the types the later chains see. The default `else` of the long chain is
`if (type != 156) return; ...`: it needs part a8 only for type 156.

The table gives per type the last part it needs (1-8). `--list` prints the branches per part (the porting checklist).

usage: tools/gen-npc-hit.py [--check] [--list]
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / 'pristine/Terraria/NPC.cs'
IDS = ROOT / 'pristine/Terraria/ID/NPCID.cs'
OUT = ROOT / 'rust/crates/terraria_rs/src/npc_hit/coverage.rs'
HEAD = 'public void HitEffect(int hitDirection = 0, double dmg = 10.0)'
# Plan 72 "10b-10a measure and split": (part, first line, last line) of pristine NPC.cs.
PARTS = [(1, 82662, 83705), (2, 83706, 84733), (3, 84734, 85774), (4, 85775, 86847), (5, 86848, 87931), (6, 87932, 88948),
         (7, 88949, 89988), (8, 89989, 91102)]
YES, NO, MAYBE = 'yes', 'no', 'maybe'


def load():
    lines = SRC.read_text().split('\n')
    idx = [i for i, l in enumerate(lines) if l.strip() == HEAD]
    assert len(idx) == 1, 'HitEffect not found exactly once'
    i = idx[0] + 1
    assert lines[i].strip() == '{'
    return lines, i, close_of(lines, i)


def close_of(lines, i):
    """The line of the `}` closing the `{` on line i."""
    d = 0
    while True:
        d += lines[i].count('{') - lines[i].count('}')
        if d == 0:
            return i
        i += 1


def parse(lines, a, b):
    """Statements of the block whose braces are lines a and b (exclusive). An `if` chain is ('if', [(cond, first, last)], else (first, last) or
    None); anything else is ('stmt', first, last). Line numbers are 0-based."""
    out = []
    i = a + 1
    while i < b:
        s = lines[i].strip()
        if s == '' or s.startswith('//'):
            i += 1
            continue
        if s.startswith('if (') and s.endswith(')'):
            branches, els = [], None
            cond, i0 = s[4:-1], i
            while True:
                last = body_end(lines, i)
                branches.append((cond, i0, last))
                i = last + 1
                n = lines[i].strip() if i < b else ''
                if n.startswith('else if (') and n.endswith(')'):
                    cond, i0 = n[9:-1], i
                    continue
                if n == 'else':
                    last = body_end(lines, i)
                    els = (i, last)
                    i = last + 1
                break
            out.append(('if', branches, els))
            continue
        if s == '{':
            raise SystemExit('bare block at line %d' % (i + 1))
        if s.endswith('{') or s.startswith(('for ', 'for(', 'while ', 'switch ')):
            raise SystemExit('unexpected top-level statement at line %d: %s' % (i + 1, s))
        out.append(('stmt', i, i))
        i += 1
    return out


def body_end(lines, i):
    """The last line of the body following the header on line i (a braced block or one statement)."""
    j = i + 1
    if lines[j].strip() == '{':
        return close_of(lines, j)
    assert lines[j].strip().endswith(';'), 'unbraced body at line %d' % (j + 1)
    return j


def sets():
    text = IDS.read_text()
    out = {}
    for name in ('IsGoldCritter', 'IsTownPet'):
        m = re.search(r'public static bool\[\] %s = Factory\.CreateBoolSet\(([^)]*)\);' % name, text)
        vals = [v.strip() for v in m.group(1).split(',')]
        if vals[0] in ('false', 'true'):
            assert vals[0] == 'false'
            vals = vals[1:]
        out[name] = {int(v) for v in vals}
    count = int(re.search(r'public static readonly short Count = (\d+);', text).group(1))
    return out, count


def split_top(e, op):
    parts, d, i, cur = [], 0, 0, ''
    while i < len(e):
        c = e[i]
        if c == '(':
            d += 1
        elif c == ')':
            d -= 1
        if d == 0 and e.startswith(op, i):
            parts.append(cur)
            cur = ''
            i += len(op)
            continue
        cur += c
        i += 1
    parts.append(cur)
    return [p.strip() for p in parts]


def strip_parens(e):
    while e.startswith('(') and e.endswith(')'):
        d = 0
        for k, c in enumerate(e):
            d += (c == '(') - (c == ')')
            if d == 0 and k < len(e) - 1:
                return e
        e = e[1:-1].strip()
    return e


CMP = {'==': lambda a, b: a == b, '!=': lambda a, b: a != b, '>=': lambda a, b: a >= b, '<=': lambda a, b: a <= b,
       '>': lambda a, b: a > b, '<': lambda a, b: a < b}


def test(e, t, st):
    """Three-valued: can condition e be true for type t?"""
    e = strip_parens(e.strip())
    p = split_top(e, '||')
    if len(p) > 1:
        r = [test(x, t, st) for x in p]
        return YES if YES in r else (NO if all(x == NO for x in r) else MAYBE)
    p = split_top(e, '&&')
    if len(p) > 1:
        r = [test(x, t, st) for x in p]
        return NO if NO in r else (YES if all(x == YES for x in r) else MAYBE)
    if e.startswith('!') and not e.startswith('!='):
        r = test(e[1:], t, st)
        return {YES: NO, NO: YES, MAYBE: MAYBE}[r]
    m = re.fullmatch(r'type (==|!=|>=|<=|>|<) (-?\d+)', e)
    if m:
        return YES if CMP[m.group(1)](t, int(m.group(2))) else NO
    m = re.fullmatch(r'NPCID\.Sets\.(\w+)\[type\]', e)
    if m and m.group(1) in st:
        return YES if t in st[m.group(1)] else NO
    return MAYBE


def part_of(first, last):
    """The part of a branch on 0-based lines first..last."""
    a, b = first + 1, last + 1
    for p, lo, hi in PARTS:
        if lo <= a and b <= hi:
            return p
    raise SystemExit('branch %d-%d crosses a part boundary' % (a, b))


def default_else(lines, els):
    """The long chain's default `else` is `if (type != N) { return; }` then the body: N, else None."""
    a, _ = els
    s = lines[a + 2].strip()
    m = re.fullmatch(r'if \(type != (\d+)\)', s)
    if m and lines[a + 4].strip() == 'return;':
        return int(m.group(1))
    return None


def walk(lines, stmts, types, st, need, trace):
    """Walks the statements for the set of types the NPC can have; adds the needed parts to `need`. Returns the types after the block."""
    for s in stmts:
        if s[0] == 'stmt':
            need.add(part_of(s[1], s[2]))
            continue
        _, branches, els = s
        after = set(types)
        for t in types:
            reached_else = True
            for cond, a, b in branches:
                r = test(cond, t, st)
                if r == NO:
                    continue
                need.add(part_of(a, b))
                trace.append((t, a))
                body = '\n'.join(lines[a:b + 1])
                for m in re.finditer(r'\bTransform\((\d+)', body):
                    after.add(int(m.group(1)))
                if r == YES:
                    reached_else = False
                    break
            if reached_else and els is not None:
                ea, eb = els
                n = default_else(lines, els)
                if n is not None:
                    if n == t:
                        need.add(part_of(ea, eb))
                    continue
                inner = parse(lines, ea + 1, eb)
                if all(x[0] == 'if' for x in inner):
                    after |= walk(lines, inner, {t}, st, need, trace)
                else:
                    need.add(part_of(ea, eb))
        types = after
    return types


def branches_of(lines, stmts, out):
    for s in stmts:
        if s[0] == 'stmt':
            out.append(('stmt', s[1], s[2], lines[s[1]].strip()))
            continue
        _, br, els = s
        for cond, a, b in br:
            out.append(('if', a, b, cond))
        if els is not None:
            ea, eb = els
            n = default_else(lines, els)
            inner = [] if n is not None else parse(lines, ea + 1, eb)
            if n is None and all(x[0] == 'if' for x in inner):
                branches_of(lines, inner, out)
            else:
                out.append(('else', ea, eb, 'else' if n is None else 'default else (type %d)' % n))


def main():
    lines, a, b = load()
    st, count = sets()
    stmts = parse(lines, a, b)
    need = []
    for t in range(count):
        n = set()
        walk(lines, stmts, {t}, st, n, [])
        need.append(max(n))
    if '--list' in sys.argv:
        out = []
        branches_of(lines, stmts, out)
        for kind, x, y, c in out:
            print('a%d %6d-%6d %4d  %s' % (part_of(x, y), x + 1, y + 1, y - x + 1, c[:110]))
        for p in range(1, 9):
            print('types native once a%d is done: %d' % (p, sum(1 for v in need if v <= p)))
        return
    rows = []
    for i in range(0, count, 32):
        rows.append('    ' + ', '.join(str(v) for v in need[i:i + 32]) + ',')
    text = ('// @generated by tools/gen-npc-hit.py from pristine NPC.cs (HitEffect) and NPCID.cs; do not edit.\n'
            '//! Per NPC type, the last part of the 10b-10a split (1-8) whose branches `HitEffect` can reach for it (plan 72, "10b-10a measure\n'
            '//! and split"). The native body runs only for types whose part is at most [`super::PARTS_DONE`].\n\n'
            '/// `NPCID.Count`.\n'
            'pub const COUNT: usize = %d;\n\n'
            '/// The last part each type needs.\n'
            'pub const NEED: [u8; COUNT] = [\n%s\n];\n' % (count, '\n'.join(rows)))
    for name, fn in (('IsGoldCritter', 'is_gold_critter'), ('IsTownPet', 'is_town_pet')):
        text += ('\n/// `NPCID.Sets.%s[ty]`.\npub fn %s(ty: i32) -> bool {\n    matches!(ty, %s)\n}\n'
                 % (name, fn, ' | '.join(str(v) for v in sorted(st[name]))))
    if '--check' in sys.argv:
        if not OUT.exists() or OUT.read_text() != text:
            print('coverage.rs is out of date: run tools/gen-npc-hit.py')
            sys.exit(1)
        print('coverage.rs is up to date')
        return
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(text)
    print('wrote %s (%d types)' % (OUT.relative_to(ROOT), count))


if __name__ == '__main__':
    main()
