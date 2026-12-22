#!/usr/bin/env python3
"""Plan 72, 10b-9h2: generate rust/crates/terraria_rs/src/wall_kill/gen.rs from pristine WorldGen.cs.

Translates two per-wall tables statement for statement into Rust: the decision part of `WorldGen.KillWall_MakeWallDust` (9h2a: the dust type chosen
from `tileCache.wall`, with its `genRand` draws) and `WorldGen.KillWall_GetItemDrops` (9h2b: the item a broken wall drops). The C# subset is small
and the decompiled text is regular (one statement per line, braces on their own lines): `int VAR = N;`, `switch (tileCache.wall)` with `case N:` /
`default:` sections ending in `break;` or `return N;` (nested switches and ifs inside), `if (...)` / `else if (...)` / `else`, `VAR = EXPR;` with
ternaries over `genRand.Next(...)`, `return N;` / `return VAR;`. Anything else stops the generator with an error, so a pristine change cannot slip
through. The dust spawn tail (the `Dust.NewDust` calls) is hand-ported in `wall_kill/mod.rs`.

usage: tools/gen-wall-kill.py [--check]
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / 'pristine/Terraria/WorldGen.cs'
OUT = ROOT / 'rust/crates/terraria_rs/src/wall_kill/gen.rs'


def method(lines, head):
    idx = [i for i, l in enumerate(lines) if l.strip() == head]
    assert len(idx) == 1, head
    i, d, seen = idx[0], 0, False
    while True:
        d += lines[i].count('{') - lines[i].count('}')
        seen = seen or '{' in lines[i]
        if seen and d == 0:
            return idx[0] + 1, lines[idx[0]:i + 1]
        i += 1


def expr(e):
    e = e.replace('tileCache.wall', 'w')
    e = re.sub(r'genRand\.Next\((-?\d+), (-?\d+)\)', r'env.rand_range(\1, \2)', e)
    e = re.sub(r'genRand\.Next\((-?\d+)\)', r'env.rand_next(\1)', e)
    m = re.fullmatch(r'\(\((.+)\) \? (-?\d+) : (-?\d+)\)', e)
    if m:
        return '(if %s { %s } else { %s })' % (m.group(1), m.group(2), m.group(3))
    if not re.fullmatch(r'[\w\s()+\-*<>=!&|,.]+', e):
        raise SystemExit('unsupported expression: ' + e)
    return e


def translate(body, var):
    """body: the method's lines between its outer braces (exclusive); var: its result variable. Returns Rust lines."""
    out = []
    stack = []  # per open C# block: 'switch', 'case', 'block'
    pending_cases = []
    ended = False  # the open case section's last statement was a return (it needs no break)
    has_default = []  # per open switch: a `default:` section was emitted
    for raw in body:
        s = raw.strip()
        ind = '    ' * (len(stack) + 1)
        if s == '':
            continue
        if (s.startswith('case ') and s.endswith(':')) or s == 'default:':
            # C# guarantees no section falls through: an open section ends at the next label (after `return`, or a block whose end is unreachable).
            if stack and stack[-1] == 'case':
                stack.pop()
                out.append('    ' * (len(stack) + 1) + '}')
                ended = False
            if s == 'default:':
                pending_cases.append('_')
                has_default[-1] = True
                continue
            v = s[5:-1].strip()
            if not re.fullmatch(r'-?\d+', v):
                raise SystemExit('unsupported case label: ' + s)
            pending_cases.append(v)
            continue
        if pending_cases:
            out.append(ind + ' | '.join(pending_cases) + ' => {')
            pending_cases = []
            stack.append('case')
            ind = '    ' * (len(stack) + 1)
        if s == 'break;':
            if not stack or stack[-1] != 'case':
                raise SystemExit('break outside a case')
            stack.pop()
            out.append('    ' * (len(stack) + 1) + '}')
            ended = False
            continue
        m = re.fullmatch(r'return (-?\d+|' + var + r');', s)
        if m:
            out.append(ind + 'return ' + m.group(1) + ';')
            ended = stack and stack[-1] == 'case'
            continue
        ended = False
        if s == '{':
            # the brace that opens a switch, if or else (the header was emitted without it)
            if out and out[-1].rstrip().endswith('match w'):
                out[-1] += ' {'
                stack.append('switch')
                has_default.append(False)
            else:
                out[-1] += ' {'
                stack.append('block')
            continue
        if s == '}':
            if stack and stack[-1] == 'case':
                stack.pop()
                out.append('    ' * (len(stack) + 1) + '}')
                ended = False
            kind = stack.pop()
            if kind == 'switch':
                if not has_default.pop():
                    out.append('    ' * (len(stack) + 2) + '_ => {}')
            out.append('    ' * (len(stack) + 1) + '}')
            continue
        m = re.fullmatch(r'int ' + var + r' = (-?\d+);', s)
        if m:
            out.append(ind + 'let mut %s: i32 = %s;' % (var, m.group(1)))
            continue
        if s == 'switch (tileCache.wall)':
            out.append(ind + 'match w')
            continue
        m = re.fullmatch(r'(else )?if \((.+)\)', s)
        if m:
            out.append(ind + ('else ' if m.group(1) else '') + 'if ' + expr(m.group(2)))
            continue
        if s == 'else':
            out.append(ind + 'else')
            continue
        m = re.fullmatch(var + r' = (.+);', s)
        if m:
            out.append(ind + '%s = %s;' % (var, expr(m.group(1))))
            continue
        raise SystemExit('unsupported statement: ' + s)
    if stack or pending_cases:
        raise SystemExit('unbalanced blocks')
    # Rust wants `} else` on one line: join an `else` line onto the previous closing brace.
    joined = []
    for l in out:
        if l.strip().startswith('else') and joined and joined[-1].strip() == '}':
            joined[-1] = joined[-1] + ' ' + l.strip()
        else:
            joined.append(l)
    return joined


def generate():
    lines = SRC.read_text(encoding='utf-8-sig').split('\n')
    start, m = method(lines, 'private static void KillWall_MakeWallDust(int i, int j, Tile tileCache)')
    assert m[1].strip() == '{'
    body = m[2:-1]
    # The spawn tail starts at `if (tileCache.wall == 348)` whose block spawns the dust.
    tail = [k for k, l in enumerate(body) if l.strip() == 'if (tileCache.wall == 348)' and 'Dust.NewDust' in body[k + 2]]
    assert len(tail) == 1, 'spawn tail not found'
    rust = translate(body[:tail[0]], 'num')
    start2, m2 = method(lines, 'private static int KillWall_GetItemDrops(Tile tileCache)')
    assert m2[1].strip() == '{'
    drops = translate(m2[2:-1], 'result')
    head = [
        '//! Generated by tools/gen-wall-kill.py from pristine WorldGen.cs: the per-wall tables of breaking a wall, statement for statement.',
        '//! Do not edit; regenerate.',
        '#![allow(unused_parens, unused_mut, unused_assignments, unreachable_code, clippy::all)]',
        'use super::WallDustEnv;',
        '',
        '/// The `num` of `KillWall_MakeWallDust` (line %d) before its spawn tail.' % start,
        'pub fn dust_type(w: i32, env: &mut impl WallDustEnv) -> i32 {',
    ]
    second = [
        '',
        '/// `KillWall_GetItemDrops(tileCache)` (line %d): the item type a broken wall drops (0 for none).' % start2,
        'pub fn item_drop(w: i32) -> i32 {',
    ]
    return '\n'.join(head + rust + ['    num', '}'] + second + drops + ['}', ''])


def main():
    text = generate()
    if '--check' in sys.argv:
        if not OUT.exists() or OUT.read_text() != text:
            print('gen-wall-kill: ' + str(OUT) + ' is out of date (run tools/gen-wall-kill.py)')
            return 1
        print('gen-wall-kill: up to date')
        return 0
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(text)
    print('gen-wall-kill: wrote ' + str(OUT) + ' (' + str(text.count('\n')) + ' lines)')
    return 0


if __name__ == '__main__':
    sys.exit(main())
