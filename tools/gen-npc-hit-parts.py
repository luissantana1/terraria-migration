#!/usr/bin/env python3
"""Plan 72, 10b-10a3 to a8: generate rust/crates/terraria_rs/src/npc_hit/a3.rs ... a8.rs from pristine NPC.cs (`NPC.HitEffect` 84734-91104).

A typed statement-for-statement translator for the C# subset these branches use: `if` chains, counting `for` loops, `try { } catch { }`, `return`,
locals (int, float, Vector2, Color, Dust, Gore), assignments to fields of `Main.dust[i]`, `Main.gore[i]`, `Main.npc[j]`, `Main.tile[x, y]` and the
NPC itself, and the calls listed in `call()`. Every C# expression keeps its type, so the int, float and double arithmetic and the implicit
conversions are C#'s; the arguments with side effects (`Main.rand`, spawns) are hoisted in C#'s evaluation order when they sit inside another host
call. Each branch becomes one function named after its pristine line; the chains keep vanilla's order. Anything the translator does not know stops
it with the source line, so a pristine change cannot slip through. The branch structure and the part boundaries come from tools/gen-npc-hit.py;
`tools/npc-hit-diff.sh` runs the result against the pristine method.

usage: tools/gen-npc-hit-parts.py [--check]
"""
import importlib.util
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / 'rust/crates/terraria_rs/src/npc_hit'
_s = importlib.util.spec_from_file_location('gen_npc_hit', ROOT / 'tools/gen-npc-hit.py')
G = importlib.util.module_from_spec(_s)
_s.loader.exec_module(G)

TOK = re.compile(r'\s*(?:(//[^\n]*)|(\d+\.\d+[fd]?|\d+[fdL]?)|([A-Za-z_]\w*)|(\+\+|--|&&|\|\||[=!<>+\-*/]=|[-+*/%<>=!?:;,.(){}\[\]]))')


class Bad(Exception):
    pass


def tokenize(lines, first, last):
    out = []
    for ln in range(first, last + 1):
        s, i = lines[ln].rstrip(), 0
        while s[i:].strip():
            m = TOK.match(s, i)
            if not m:
                raise SystemExit('line %d: cannot read %r' % (ln + 1, s[i:]))
            i = m.end()
            if m.group(2):
                out.append(('num', m.group(2), ln))
            elif m.group(3):
                out.append(('id', m.group(3), ln))
            elif m.group(4):
                out.append(('op', m.group(4), ln))
    return out


# An expression: Rust code, C# type (int float double bool vec color dust gore ...), precedence, impure (has a host call that is an event).
class X:
    def __init__(self, code, ty, prec=20, impure=False, lit=None):
        self.code, self.ty, self.prec, self.impure, self.lit = code, ty, prec, impure, lit

    def at(self, p):
        return self.code if self.prec >= p else '(' + self.code + ')'


ATOM, UNARY, CAST, MUL, ADD, CMP, AND, OR, LOW = 20, 15, 13, 12, 11, 9, 8, 7, 1
INTS = {'type': 'ty', 'life': 'life', 'lifeMax': 'life_max', 'width': 'width', 'height': 'height', 'alpha': 'alpha', 'whoAmI': 'who',
        'direction': 'direction', 'spriteDirection': 'sprite_direction', 'altTexture': 'alt_texture'}
FLOATS = {'rotation': 'rotation', 'scale': 'scale'}
VECS = {'position': 'pos', 'velocity': 'vel', 'Center': 'center', 'Left': 'left', 'Right': 'right', 'Top': 'top', 'Bottom': 'bottom'}
FLAGS = {'IsShimmerVariant': 'SHIMMER_VARIANT', 'wet': 'WET'}
MAIN = {'expertMode': ('EXPERT', 'bool'), 'remixWorld': ('REMIX', 'bool'), 'getGoodWorld': ('GOOD_WORLD', 'bool')}
DUSTF = {'scale': ('SCALE', 'float'), 'fadeIn': ('FADE_IN', 'float'), 'alpha': ('ALPHA', 'int'), 'noGravity': ('NO_GRAVITY', 'bool'),
         'noLight': ('NO_LIGHT', 'bool'), 'color': ('COLOR', 'color')}
GOREF = {'scale': ('SCALE', 'float'), 'alpha': ('ALPHA', 'int')}


def fl(lit):
    """A Rust float literal for a C# one."""
    s = lit.rstrip('fd')
    return s if '.' in s else s + '.0'


def conv(x, ty):
    """C#'s implicit conversion of x to ty."""
    if x.ty == ty:
        return x
    if x.ty in ('int', 'byte') and ty in ('float', 'double'):
        if x.lit is not None:
            return X(fl(x.lit), ty, x.prec, False, None)
        return X(x.at(CAST) + (' as f32' if ty == 'float' else ' as f64'), ty, CAST, x.impure)
    if x.ty == 'float' and ty == 'double':
        return X(x.at(CAST) + ' as f64', 'double', CAST, x.impure)
    if x.ty == 'byte' and ty == 'int':
        return X(x.code, 'int', x.prec, x.impure, x.lit)
    raise Bad('no implicit conversion %s -> %s: %s' % (x.ty, ty, x.code))


class Unit:
    """One translated C# block."""

    def __init__(self, toks, scope=None):
        self.t, self.i = toks, 0
        self.scopes = [dict(scope or {})]
        self.n = 0
        self.in_try = False
        # Names assigned after their declaration (for `let mut`).
        self.mut = set()
        for k in range(len(toks) - 1):
            if toks[k][0] != 'id' or (k and toks[k - 1][1] == '.'):
                continue
            nxt = toks[k + 1][1]
            decl = k and toks[k - 1][0] == 'id' and toks[k - 1][1] not in ('return', 'else')
            if nxt in ('=', '+=', '-=', '*=', '/=', '++', '--') and not decl:
                self.mut.add(toks[k][1])
            if nxt == '.' and toks[k + 2][1] in ('X', 'Y') and toks[k + 3][1] in ('=', '+=', '-=', '*=', '/=', '++', '--'):
                self.mut.add(toks[k][1])

    # tokens
    def pk(self, d=0):
        return self.t[self.i + d][1] if self.i + d < len(self.t) else None

    def nx(self):
        self.i += 1
        return self.t[self.i - 1][1]

    def ex(self, s):
        if self.pk() != s:
            raise Bad('expected %r, found %r' % (s, self.pk()))
        self.i += 1

    def acc(self, s):
        if self.pk() == s:
            self.i += 1
            return True
        return False

    def look(self, name):
        for s in reversed(self.scopes):
            if name in s:
                return s[name]
        return None

    def tmp(self):
        self.n += 1
        return 't%d' % self.n

    # expressions
    def expr(self):
        c = self.binary(0)
        if self.acc('?'):
            a = self.expr()
            self.ex(':')
            b = self.expr()
            ty = a.ty if a.ty == b.ty else ('float' if 'float' in (a.ty, b.ty) else None)
            if ty is None or c.ty != 'bool':
                raise Bad('ternary of %s and %s' % (a.ty, b.ty))
            a, b = conv(a, ty), conv(b, ty)
            return X('if %s { %s } else { %s }' % (c.code, a.code, b.code), ty, LOW, c.impure or a.impure or b.impure)
        return c

    LEVELS = [(['||'], OR), (['&&'], AND), (['==', '!='], CMP), (['<', '>', '<=', '>='], CMP), (['+', '-'], ADD), (['*', '/'], MUL)]

    def binary(self, lv):
        if lv == len(self.LEVELS):
            return self.unary()
        ops, prec = self.LEVELS[lv]
        a = self.binary(lv + 1)
        while self.pk() in ops:
            op = self.nx()
            b = self.binary(lv + 1)
            a = self.bin(a, op, b, prec)
        return a

    def bin(self, a, op, b, prec):
        imp = a.impure or b.impure
        if prec in (OR, AND):
            if a.ty != 'bool' or b.ty != 'bool':
                raise Bad('logic on %s, %s' % (a.ty, b.ty))
            # Rust warns on neither; keep C#'s grouping explicit.
            pa = a.at(prec)
            pb = b.at(prec + 1)
            return X('%s %s %s' % (pa, op, pb), 'bool', prec, imp)
        if 'vec' in (a.ty, b.ty):
            if a.ty == b.ty == 'vec':
                f = {'+': 'add', '-': 'sub', '*': 'vmul'}.get(op)
                if not f:
                    raise Bad('vector %s vector' % op)
                return X('%s(%s, %s)' % (f, a.code, b.code), 'vec', ATOM, imp)
            if a.ty == 'vec' and op in '*/':
                return X('%s(%s, %s)' % ('mul' if op == '*' else 'vdiv', a.code, conv(b, 'float').code), 'vec', ATOM, imp)
            raise Bad('%s %s %s' % (a.ty, op, b.ty))
        num = ('byte', 'int', 'float', 'double')
        if a.ty not in num or b.ty not in num:
            raise Bad('%s %s %s' % (a.ty, op, b.ty))
        ty = num[max(num.index(a.ty), num.index(b.ty), 1)]
        a, b = conv(a, ty), conv(b, ty)
        if ty == 'int' and op == '*' and 'life_max' in a.code + b.code:
            return X('%s.wrapping_mul(%s)' % (a.at(ATOM), b.code), 'int', ATOM, imp)
        # `x as T < y` does not parse in Rust.
        pa = '(%s)' % a.code if (prec == CMP and re.search(r' as f?i?\d+$', a.code)) else a.at(prec)
        return X('%s %s %s' % (pa, op, b.at(prec + 1)), 'bool' if prec == CMP else ty, prec, imp)

    def unary(self):
        p = self.pk()
        if p == '-':
            self.nx()
            a = self.unary()
            if a.lit is not None:
                return X('-' + a.code, a.ty, UNARY, False, '-' + a.lit)
            return X('-' + a.at(UNARY), a.ty, UNARY, a.impure)
        if p == '!':
            self.nx()
            a = self.unary()
            return X('!' + a.at(UNARY), 'bool', UNARY, a.impure)
        if p == '(' and self.pk(1) in ('int', 'float', 'double', 'byte') and self.pk(2) == ')':
            self.nx()
            ty = self.nx()
            self.nx()
            return self.cast(self.unary(), ty)
        return self.postfix()

    def cast(self, a, ty):
        if a.ty == ty:
            return a
        if ty == 'int' and a.ty in ('float', 'double'):
            return X('%s(%s)' % ('cs_int' if a.ty == 'float' else 'cs_int_d', a.code), 'int', ATOM, a.impure)
        if ty == 'byte' and a.ty == 'int':
            return X('(%s as u8 as i32)' % a.at(CAST), 'byte', ATOM, a.impure)
        if ty == 'float' and a.ty == 'double':
            if re.fullmatch(r'e\.rand_double\(\)', a.code):
                return X('e.next_float()', 'float', ATOM, True)
            return X(a.at(CAST) + ' as f32', 'float', CAST, a.impure)
        return conv(a, ty)

    def args(self):
        """Call arguments: [(name or None, X)]."""
        self.ex('(')
        out = []
        while not self.acc(')'):
            name = None
            if self.t[self.i][0] == 'id' and self.pk(1) == ':':
                name = self.nx()
                self.nx()
            out.append((name, self.expr()))
            if self.pk() != ')':
                self.ex(',')
        return out

    def host(self, fmt, args, ty):
        """A call on `e` with the argument expressions; the impure ones (and, to keep the order, nothing else can matter) become `let`s first."""
        pre, codes = [], []
        for a in args:
            if a.impure:
                v = self.tmp()
                pre.append('let %s = %s;' % (v, a.code))
                codes.append(v)
            else:
                codes.append(a.code)
        code = fmt.format(*codes)
        if pre:
            return X('{ %s %s }' % (' '.join(pre), code), ty, ATOM, True)
        return X(code, ty, ATOM, True)

    def postfix(self):
        a = self.primary()
        while True:
            p = self.pk()
            if p == '.':
                self.nx()
                a = self.member(a, self.nx())
            elif p == '[' and a.ty in ('arr_ai', 'arr_localAI'):
                self.nx()
                k = self.expr()
                self.ex(']')
                a = X('e.npc().%s[%s]' % ('ai' if a.ty == 'arr_ai' else 'local_ai', k.code), 'float')
            else:
                return a

    def member(self, a, m):
        if a.ty == 'vec':
            if m in ('X', 'Y'):
                pm = re.fullmatch(r'e\.npc\(\)\.(pos|vel)\(\)', a.code)
                if pm:
                    return X('e.npc().%s_%s' % (pm.group(1), m.lower()), 'float')
                return X('%s.%d' % (a.code, m == 'Y'), 'float', ATOM, a.impure)
            if m == 'Length':
                self.ex('(')
                self.ex(')')
                return X('length(%s)' % a.code, 'float', ATOM, a.impure)
            if m == 'RotatedBy':
                (_, r), = self.args()
                return X('rotated_by(%s, %s)' % (a.code, conv(r, 'double').code), 'vec', ATOM, a.impure or r.impure)
        if a.ty == 'float' and m == 'ToRotationVector2':
            self.ex('(')
            self.ex(')')
            return X('rotation_vector(%s)' % a.code, 'vec', ATOM, a.impure)
        if a.ty == 'bool' and m == 'ToDirectionInt':
            self.ex('(')
            self.ex(')')
            return X('(if %s { 1 } else { -1 })' % a.code, 'int', ATOM, a.impure)
        if a.ty in ('dust', 'gore'):
            return self.field_get(a, m)
        if a.ty == 'tile' and m == 'liquid':
            return X(self.tile('GET_LIQUID', a.code), 'byte', ATOM, True)
        raise Bad('member %s of %s' % (m, a.ty))

    def field_get(self, h, m):
        mod = 'dustf' if h.ty == 'dust' else 'goref'
        if m == 'velocity':
            return X('e.%s_vel(%s)' % (h.ty, h.code), 'vec', ATOM, True)
        if m == 'position' and h.ty == 'dust':
            return X('e.dust_pos(%s)' % h.code, 'vec', ATOM, True)
        c, ty = (DUSTF if h.ty == 'dust' else GOREF)[m]
        if ty == 'float':
            return X('e.%s_f(%s, %s::%s)' % (h.ty, h.code, mod, c), 'float', ATOM, True)
        if ty == 'color':
            return X('(e.%s_get(%s, %s::%s) as Color)' % (h.ty, h.code, mod, c), 'color', ATOM, True)
        raise Bad('read of %s.%s' % (h.ty, m))

    def tile(self, code, xy, extra=''):
        if not self.in_try:
            raise Bad('tile access outside try')
        return 'e.try_call(call::%s, &mut [%s%s])?' % (code, xy, extra)

    def vec(self, args):
        if len(args) == 1:
            c = conv(args[0], 'float')
            if c.impure:
                raise Bad('new Vector2(impure)')
            return X('(%s, %s)' % (c.code, c.code), 'vec')
        a, b = (conv(x, 'float') for x in args)
        if (a.code, b.code) in (('e.npc().pos_x', 'e.npc().pos_y'),):
            return X('e.npc().pos()', 'vec')
        return X('(%s, %s)' % (a.code, b.code), 'vec', ATOM, a.impure or b.impure)

    def primary(self):
        kind, s, _ = self.t[self.i]
        self.i += 1
        if s == '(':
            a = self.expr()
            self.ex(')')
            return X('(' + a.code + ')', a.ty, ATOM, a.impure) if a.prec == LOW else a
        if kind == 'num':
            if s.endswith('f'):
                return X(fl(s), 'float', ATOM, False, s)
            if '.' in s:
                return X(s, 'double', ATOM, False, s)
            return X(s, 'int', ATOM, False, s)
        if kind != 'id':
            raise Bad('unexpected %r' % s)
        if s == 'default':
            return X('DEFAULT', 'default')
        if s == 'null':
            return X('null', 'null')
        if s in ('true', 'false'):
            return X(s, 'bool')
        if s == 'this':
            self.ex('.')
            self.ex('color')
            return X('e.npc().color', 'color')
        if s == 'byte':
            self.ex('.')
            self.ex('MaxValue')
            return X('255', 'byte')
        if s == 'new':
            what = self.nx()
            args = [x for _, x in self.args()]
            if what == 'Vector2':
                return self.vec(args)
            if what == 'Color' and all(a.ty == 'int' and a.lit for a in args):
                return X('%s(%s)' % ('rgb' if len(args) == 3 else 'rgba', ', '.join(a.code for a in args)), 'color')
            raise Bad('new ' + what)
        v = self.look(s)
        if v:
            return X(s, v)
        if self.pk() == '(':
            return self.call(s)
        if self.pk() == '.' and s in ('Main', 'Dust', 'Gore', 'Vector2', 'Color', 'MathF', 'Math', 'Utils', 'WorldGen', 'NPCID', 'Projectile', 'NetMessage',
                                      'SoundEngine', 'SoundID', 'Matrix', 'ParticleOrchestrator'):
            return self.static(s)
        if s in INTS:
            return X('e.npc().' + INTS[s], 'int')
        if s in FLOATS:
            return X('e.npc().' + FLOATS[s], 'float')
        if s in VECS:
            return X('e.npc().%s()' % VECS[s], 'vec')
        if s in FLAGS:
            return X('e.npc().has(flag::%s)' % FLAGS[s], 'bool')
        if s == 'IsMechQueenUp':
            return X('e.call(call::IS_MECH_QUEEN_UP, 0) != 0', 'bool', CMP, True)
        if s == 'hitDirection':
            return X('hd', 'int')
        if s == 'dmg':
            return X('dmg', 'double')
        if s in ('ai', 'localAI'):
            return X(s, 'arr_' + s)
        raise Bad('unknown name ' + s)

    def static(self, cls):
        self.ex('.')
        m = self.nx()
        k = cls + '.' + m
        if k == 'MathF.PI':
            return X('PI', 'float')
        if k in ('Vector2.UnitX', 'Vector2.UnitY', 'Vector2.One', 'Vector2.Zero'):
            return X({'UnitX': '(1.0, 0.0)', 'UnitY': '(0.0, 1.0)', 'One': '(1.0, 1.0)', 'Zero': '(0.0, 0.0)'}[m], 'vec')
        if k == 'Color.White':
            return X('rgb(255, 255, 255)', 'color')
        if k == 'Color.Lerp':
            a, b, t = (x for _, x in self.args())
            return X('color_lerp(%s, %s, %s)' % (a.code, b.code, conv(t, 'float').code), 'color', ATOM, a.impure or b.impure or t.impure)
        if k == 'Vector2.Lerp':
            a, b, t = (x for _, x in self.args())
            return X('vlerp(%s, %s, %s)' % (a.code, b.code, conv(t, 'float').code), 'vec', ATOM, a.impure or b.impure)
        if k == 'Vector2.Normalize':
            (_, a), = self.args()
            return X('normalize(%s)' % a.code, 'vec', ATOM, a.impure)
        if k == 'Vector2.Transform':
            self.ex('(')
            v = self.expr()
            for t in (',', 'Matrix', '.', 'CreateRotationZ', '('):
                self.ex(t)
            r = conv(self.expr(), 'float')
            self.ex(')')
            self.ex(')')
            return X('transform_z(%s, %s)' % (v.code, r.code), 'vec', ATOM, v.impure or r.impure)
        if k == 'Math.Max' or k == 'Math.Min':
            a, b = (x for _, x in self.args())
            if a.ty != 'int' or b.ty != 'int':
                raise Bad(k)
            return X('%s.%s(%s)' % (b.at(ATOM), m.lower(), a.code) if a.lit else '%s.%s(%s)' % (a.at(ATOM), m.lower(), b.code), 'int', ATOM, a.impure or b.impure)
        if k == 'Main.rand':
            self.ex('.')
            f = self.nx()
            a = [x for _, x in self.args()]
            if f == 'Next' and len(a) in (1, 2):
                return self.host('e.rand_next({})' if len(a) == 1 else 'e.rand_range({}, {})', a, 'int')
            if f == 'NextDouble':
                return X('e.rand_double()', 'double', ATOM, True)
            if f == 'NextFloat' and not a:
                return X('e.next_float()', 'float', ATOM, True)
            raise Bad('Main.rand.' + f)
        if k == 'Main.dust' or k == 'Main.gore' or k == 'Main.npc':
            self.ex('[')
            i = self.expr()
            self.ex(']')
            if k == 'Main.npc':
                return X(i.code, 'npc', ATOM, i.impure)
            return X(i.code, m, ATOM, i.impure)
        if k == 'Main.tile':
            self.ex('[')
            x = self.expr()
            self.ex(',')
            y = self.expr()
            self.ex(']')
            return X('%s, %s' % (x.code, y.code), 'tile')
        if k == 'Main.netMode':
            return X('e.npc().net_mode', 'int')
        if k == 'Main.myPlayer':
            return X('e.npc().my_player', 'int')
        if k == 'Main.maxNPCs':
            return X('MAX_NPCS', 'int')
        if k in ('Main.maxTilesY', 'Main.screenWidth'):
            return X('e.call(call::%s, 0)' % {'maxTilesY': 'MAX_TILES_Y', 'screenWidth': 'SCREEN_WIDTH'}[m], 'int', ATOM, True)
        if k == 'Main.screenPosition':
            self.ex('.')
            self.ex('Y')
            return X('float(e.call(call::SCREEN_POSITION_Y, 0))', 'float', ATOM, True)
        if k == 'Main.player':
            for t in ('[', 'Main', '.', 'myPlayer', ']', '.', 'position', '.', 'Y'):
                self.ex(t)
            return X('float(e.call(call::MY_PLAYER_POSITION_Y, 0))', 'float', ATOM, True)
        if cls == 'Main' and m in MAIN:
            return X('e.npc().has(flag::%s)' % MAIN[m][0], 'bool')
        if k == 'Main.hslToRgb':
            a = [conv(x, 'float') for _, x in self.args()]
            return X('hsl_to_rgb(%s)' % ', '.join(x.code for x in a), 'color', ATOM, any(x.impure for x in a))
        if k == 'WorldGen.Skyblock':
            self.ex('.')
            self.ex('lowTiles')
            return X('e.npc().has(flag::LOW_TILES)', 'bool')
        if k == 'WorldGen.SolidTile':
            x, y = (a for _, a in self.args())
            return X(self.tile('SOLID_TILE', '%s, %s' % (x.code, y.code)) + ' != 0', 'bool', CMP, True)
        if k == 'NPCID.Sets':
            self.ex('.')
            f = self.nx()
            for t in ('[', 'type', ']'):
                self.ex(t)
            return X('coverage::%s(e.npc().ty)' % {'IsGoldCritter': 'is_gold_critter', 'IsTownPet': 'is_town_pet'}[f], 'bool')
        if k == 'Utils.RandomVector2':
            for t in ('(', 'Main', '.', 'rand', ','):
                self.ex(t)
            a = conv(self.expr(), 'float')
            self.ex(',')
            b = conv(self.expr(), 'float')
            self.ex(')')
            return self.host('e.random_vector2({}, {})', [a, b], 'vec')
        if k == 'Utils.SelectRandom':
            for t in ('<', 'int', '>', '(', 'Main', '.', 'rand'):
                self.ex(t)
            c = []
            while self.acc(','):
                c.append(self.expr().code)
            self.ex(')')
            return X('e.select_random(&[%s])' % ', '.join(c), 'int', ATOM, True)
        if self.pk() == '(':
            return self.call(k)
        raise Bad('unknown ' + k)

    def bind(self, sig):
        """Arguments bound to a signature [(name, type, default code)]: Xs in the signature's order."""
        got = {}
        for i, (name, x) in enumerate(self.args()):
            got[name or sig[i][0]] = x
        out = []
        for name, ty, dflt in sig:
            x = got.pop(name, None)
            if x is None:
                if dflt is None:
                    raise Bad('missing argument ' + name)
                x = X(dflt, ty)
            elif x.ty == 'default':
                x = X('DEFAULT' if ty == 'color' else '(0.0, 0.0)', ty)
            out.append(conv(x, ty))
        if got:
            raise Bad('extra arguments %s' % list(got))
        return out

    DUST = [('Position', 'vec', None), ('Width', 'int', None), ('Height', 'int', None), ('Type', 'int', None), ('SpeedX', 'float', '0.0'),
            ('SpeedY', 'float', '0.0'), ('Alpha', 'int', '0'), ('newColor', 'color', 'DEFAULT'), ('Scale', 'float', '1.0')]
    GORE = [('Position', 'vec', None), ('Velocity', 'vec', None), ('Type', 'int', None), ('Scale', 'float', '1.0')]

    def call(self, k):
        if k == 'Dust.NewDust':
            a = self.bind(self.DUST)
            if [x.code for x in a[:3]] == ['e.npc().pos()', 'e.npc().width', 'e.npc().height']:
                if [x.code for x in a[6:]] == ['0', 'DEFAULT', '1.0']:
                    return self.host('e.dust({}, {}, {})', a[3:6], 'int')
                return self.host('e.dust_full({}, {}, {}, {}, {}, {})', a[3:], 'int')
            return self.host('e.dust_at({}, {}, {}, {}, {}, {}, {}, {}, {})', a, 'int')
        if k in ('Gore.NewGore', 'Gore.NewGoreDirect'):
            a = self.bind(self.GORE)
            ty = 'int' if k == 'Gore.NewGore' else 'gore'
            if a[1].code == 'e.npc().vel()':
                return self.host('e.gore_v({}, {}, {})', [a[0], a[2], a[3]], ty)
            return self.host('e.gore({}, {}, {}, {})', a, ty)
        if k == 'NewNPC':
            self.source('GetSpawnSource_NPCHurt')
            a = [x for _, x in self.args_rest()]
            if len(a) == 3:
                a.append(X('0', 'int'))
            if len(a) != 4 or any(x.ty != 'int' for x in a):
                raise Bad('NewNPC arguments')
            return self.host('e.call_with(call::NEW_NPC, &mut [{}, {}, {}, {}])', a, 'int')
        if k == 'Projectile.NewProjectile':
            self.source('GetSpawnSource_ForProjectile')
            a = [x for _, x in self.args_rest()]
            tys = ['float'] * 4 + ['int', 'int', 'float', 'int']
            a = [conv(x, t) for x, t in zip(a, tys, strict=True)]
            return self.host('e.call_with(call::NEW_PROJECTILE, &mut [bits({}), bits({}), bits({}), bits({}), {}, {}, bits({}), {}])', a, 'int')
        if k == 'NetMessage.SendData':
            a = [x for _, x in self.args()]
            if [x.code for x in a[:4]] != ['23', '-1', '-1', 'null'] or len(a) != 5:
                raise Bad('SendData arguments')
            return self.host('e.call(call::SEND_DATA_NPC, {})', [a[4]], 'void')
        if k == 'SoundEngine.PlaySound':
            if self.pk(1) == 'SoundID':
                for t in ('(', 'SoundID', '.', 'Item10', ',', 'position', ')'):
                    self.ex(t)
                return X('e.call(call::PLAY_ITEM10, 0)', 'void', ATOM, True)
            a = [x for _, x in self.args()]
            if len(a) != 4 or any(x.ty != 'int' for x in a):
                raise Bad('PlaySound arguments')
            return self.host('e.call_with(call::PLAY_SOUND, &mut [{}, {}, {}, {}])', a, 'void')
        if k == 'Utils.PoofOfSmoke':
            (_, a), = self.args()
            return self.host('super::a5::poof_of_smoke(e, {})', [a], 'void')
        if k == 'RedHatSkeletronAdjustmentsEnabled':
            self.ex('(')
            self.ex(')')
            return X('e.npc().red_hat_skeletron()', 'bool')
        if k == 'WorldGen.SquareTileFrame':
            x, y = (a for _, a in self.args())
            return X(self.tile('SQUARE_TILE_FRAME', '%s, %s' % (x.code, y.code)), 'void', ATOM, True)
        if k == 'ParticleOrchestrator.RequestParticleSpawn':
            for t in ('(', 'clientOnly', ':', 'true', ',', 'ParticleOrchestraType', '.', 'ShimmerArrow', ',', 'new', 'ParticleOrchestraSettings', '{',
                      'PositionInWorld', '=', 'Center', ',', 'MovementVector', '=', 'velocity', '}', ')'):
                self.ex(t)
            return X('e.call(call::SHIMMER_ARROW, 0)', 'void', ATOM, True)
        raise Bad('unknown call ' + k)

    def source(self, name):
        for t in ('(', name, '(', ')', ','):
            self.ex(t)

    def args_rest(self):
        self.i -= 1
        self.t[self.i] = ('op', '(', self.t[self.i][2])
        r = self.args()
        return r

    # statements: lists of Rust lines
    def block(self):
        """A braced block's statements (the braces consumed), or one statement."""
        if not self.acc('{'):
            return self.stmt()
        self.scopes.append({})
        out = []
        while not self.acc('}'):
            out += self.stmt()
        self.scopes.pop()
        return out

    @staticmethod
    def ind(ls):
        return ['    ' + l for l in ls]

    def event(self, x):
        """An expression statement."""
        c = x.code
        m = re.fullmatch(r'\{ ((?:let \w+ = .*?; )+)(.*) \}', c)
        if m and not re.search(r'[{}]', m.group(1)):
            return [s.strip() + ';' for s in m.group(1).strip().split(';') if s.strip()] + [m.group(2) + ';']
        return [c + ';']

    def stmt(self):
        s = self.pk()
        if s == '{':
            raise Bad('bare block')
        if s == 'if':
            self.nx()
            self.ex('(')
            c = self.expr()
            self.ex(')')
            out = ['if %s {' % c.code] + self.ind(self.block())
            while self.pk() == 'else':
                self.nx()
                if self.acc('if'):
                    self.ex('(')
                    c = self.expr()
                    self.ex(')')
                    out += ['} else if %s {' % c.code] + self.ind(self.block())
                else:
                    out += ['} else {'] + self.ind(self.block())
                    break
            return out + ['}']
        if s == 'for':
            return self.loop()
        if s == 'try':
            return self.try_()
        if s == 'return':
            self.nx()
            self.ex(';')
            if self.in_try:
                raise Bad('return inside try')
            return ['return;']
        out = self.simple()
        self.ex(';')
        return out

    def loop(self):
        self.nx()
        self.ex('(')
        self.scopes.append({})
        start = self.i
        init = [] if self.pk() == ';' else self.simple()
        self.ex(';')
        cond = self.expr()
        self.ex(';')
        inc = self.simple()
        self.ex(')')
        head = [t[1] for t in self.t[start:self.i]]
        body = self.block()
        self.scopes.pop()
        # `for (int i = A; i < B; i++)` with literal bounds and `i` only read: a Rust range.
        m = re.fullmatch(r'int (\w+) = (- )?(\d+) ; \1 (<=?) (\d+) ; \1 \+\+ \)', ' '.join(head))
        if m:
            v = m.group(1)
            used = any(re.search(r'\b%s\b' % v, l) for l in body)
            return ['for %s in %s%s..%s%s {' % (v if used else '_', '-' if m.group(2) else '', m.group(3), '=' if m.group(4) == '<=' else '', m.group(5))] \
                + self.ind(body) + ['}']
        lines = ['while %s {' % cond.code] + self.ind(body + inc) + ['}']
        if init and not init[0].startswith('let '):
            raise Bad('loop init')
        return init + lines

    def try_(self):
        self.nx()
        # Every `return` of the tries is the last statement of both the body and the catch.
        j, d = self.i, 0
        while True:
            d += {'{': 1, '}': -1}.get(self.t[j][1], 0)
            if d == 0:
                break
            j += 1
        ret = [t[1] for t in self.t[j - 2:j]] == ['return', ';']
        want = ['catch', '{', 'return', ';', '}'] if ret else ['catch', '{', '}']
        if [t[1] for t in self.t[j + 1:j + 1 + len(want)]] != want:
            raise Bad('try/catch shape')
        self.ex('{')
        self.scopes.append({})
        self.in_try = True
        body = []
        while self.i < j - (2 if ret else 0):
            body += self.stmt()
        self.in_try = False
        self.scopes.pop()
        self.i = j + 1 + len(want)
        return ['// try { ... } catch { }: a managed exception ends the block.', 'let _ = (|| -> Option<()> {'] + self.ind(body + ['Some(())']) + ['})();'] \
            + (['return;'] if ret else [])

    TYPES = {'int': 'int', 'float': 'float', 'Vector2': 'vec', 'Color': 'color', 'Dust': 'dust', 'Gore': 'gore'}

    def simple(self):
        s = self.pk()
        if s in self.TYPES and self.t[self.i + 1][0] == 'id':
            self.nx()
            name, ty = self.nx(), self.TYPES[s]
            self.ex('=')
            x = conv(self.expr(), ty)
            self.scopes[-1][name] = ty
            ann = ': i32' if ty == 'int' and x.lit is not None else ': f32' if ty == 'float' and x.lit is not None else ''
            return ['let %s%s%s = %s;' % ('mut ' if name in self.mut else '', name, ann, x.code)]
        # An assignment target or a call.
        save = self.i
        tgt = self.target()
        if tgt and self.pk() in ('=', '+=', '-=', '*=', '/=', '++', '--'):
            op = self.nx()
            return self.assign(tgt, op)
        self.i = save
        x = self.expr()
        if x.ty == 'tilecall':
            return [x.code + ';']
        if not x.impure:
            raise Bad('statement without effect: ' + x.code)
        return self.event(x)

    def target(self):
        """(kind, handle code, [members]) of an assignment target, or None for a call statement."""
        s = self.pk()
        v = self.look(s)
        if v:
            self.nx()
            mem = []
            while self.acc('.'):
                mem.append(self.nx())
            return (v, s, mem)
        if s in ('localAI', 'ai') and self.pk(1) == '[':
            self.nx()
            self.nx()
            k = self.nx()
            self.ex(']')
            return ('self', '', [s, k])
        if s == 'netUpdate':
            self.nx()
            return ('self', '', [s])
        if s == 'Main' and self.pk(2) in ('dust', 'gore', 'npc', 'tile'):
            h = self.static(self.nx())
            mem = []
            while self.acc('.'):
                mem.append(self.nx())
                if mem[-1] == 'ai':
                    self.ex('[')
                    mem.append(self.nx())
                    self.ex(']')
                if self.pk() == '(':
                    a = self.args()
                    if h.ty == 'npc' and mem == ['SetDefaults']:
                        self.pending = self.host('e.call_with(call::NPC_SET_DEFAULTS, &mut [%s, {}])' % h.code, [a[0][1]], 'void')
                        return ('call', '', [])
                    if h.ty == 'tile' and mem[0] in ('lava', 'honey') and a[0][0] == mem[0]:
                        self.pending = X(self.tile('SET_' + mem[0].upper(), h.code, ', (%s) as i32' % a[0][1].code), 'void', ATOM, True)
                        self.pending.code = self.pending.code.replace('(true) as i32', '1').replace('(false) as i32', '0')
                        return ('call', '', [])
                    raise Bad('method %s' % mem)
            return (h.ty, h.code, mem)
        return None

    def assign(self, tgt, op):
        kind, h, mem = tgt
        if op in ('++', '--'):
            rhs, bop = X('1.0' if kind != 'int' else '1', 'float' if kind != 'int' else 'int'), op[0]
        else:
            rhs, bop = self.expr(), op[0] if len(op) == 2 else None

        def put(get, ty):
            """The new value: rhs, or `get bop rhs` (the old value is read first, as C# does)."""
            if bop is None:
                if rhs.ty == 'default':
                    raise Bad('default')
                return conv(rhs, ty)
            r = self.bin(get, bop, rhs, ADD if bop in '+-' else MUL)
            if r.ty != ty:
                raise Bad('compound assignment type %s to %s' % (r.ty, ty))
            return r

        if kind in ('int', 'float', 'color', 'vec') and not mem:
            v = put(X(h, kind), kind)
            if bop and rhs.ty == kind and kind in ('int', 'float'):
                return ['%s %s= %s;' % (h, bop, rhs.code)]
            return ['%s = %s;' % (h, v.code)]
        if kind == 'vec':
            c = '%s.%d' % (h, mem[0] == 'Y')
            return ['%s = %s;' % (c, put(X(c, 'float'), 'float').code)]
        if kind in ('dust', 'gore') and not mem:
            if bop or rhs.ty != kind:
                raise Bad('handle assignment')
            return ['%s = %s;' % (h, rhs.code)]
        if kind in ('dust', 'gore'):
            o, f = X(h, kind), mem[0]
            if f in ('velocity', 'position'):
                if len(mem) == 2:
                    if f != 'velocity':
                        raise Bad('position component')
                    c = 'VEL_' + mem[1]
                    mod = 'dustf' if kind == 'dust' else 'goref'
                    v = put(X('e.%s_f(%s, %s::%s)' % (kind, h, mod, c), 'float', ATOM, True), 'float')
                    return self.event(self.host('e.set_%s_f(%s, %s::%s, {})' % (kind, h, mod, c), [v], 'void'))
                if kind == 'dust' and f == 'velocity' and bop == '*' and rhs.ty == 'float' and not rhs.impure:
                    return ['e.dust_vel_mul(%s, %s);' % (h, rhs.code)]
                get = X('e.%s_%s(%s)' % (kind, f[:3], h), 'vec', ATOM, True)
                return self.event(self.host('e.set_%s_%s(%s, {})' % (kind, f[:3], h), [put(get, 'vec')], 'void'))
            c, ty = (DUSTF if kind == 'dust' else GOREF)[f]
            mod = 'dustf' if kind == 'dust' else 'goref'
            v = put(self.field_get(o, f) if bop else None, ty)
            if ty == 'float':
                return self.event(self.host('e.set_%s_f(%s, %s::%s, {})' % (kind, h, mod, c), [v], 'void'))
            if ty == 'bool' and v.code in ('true', 'false'):
                if f == 'noGravity':
                    return ['e.set_no_gravity(%s, %s);' % (h, v.code)]
                return ['e.%s_set(%s, %s::%s, %d);' % (kind, h, mod, c, v.code == 'true')]
            return self.event(self.host('e.%s_set(%s, %s::%s, {}%s)' % (kind, h, mod, c, ' as i32' if ty == 'color' else ''), [v], 'void'))
        if kind == 'npc':
            if mem[0] == 'velocity' and len(mem) == 1:
                return self.event(self.host('e.set_npc_vel(%s, {})' % h, [put(None, 'vec')], 'void'))
            if mem[0] == 'velocity':
                fld = 'VEL_' + mem[1]
                v = put(X('e.npc_f(%s, npcf::%s, 0)' % (h, fld), 'float', ATOM, True), 'float')
                return self.event(self.host('e.set_npc_vel_%s(%s, {})' % (mem[1].lower(), h), [v], 'void'))
            if mem[0] == 'ai' and bop is None:
                return self.event(self.host('e.set_npc_f(%s, npcf::AI, %s, {})' % (h, mem[1]), [conv(rhs, 'float')], 'void'))
            if mem == ['netUpdate'] and rhs.code == 'true':
                return ['e.npc_set(%s, npcf::NET_UPDATE, 0, 1, 0);' % h]
        if kind == 'tile' and mem == ['liquid'] and bop is None:
            r = rhs
            if r.impure:
                t = self.tmp()
                return ['let %s = %s;' % (t, r.code), self.tile('SET_LIQUID', h, ', ' + t) + ';']
            return [self.tile('SET_LIQUID', h, ', ' + r.code) + ';']
        if kind == 'self' and bop is None:
            if mem == ['netUpdate']:
                return ['e.npc_set(e.npc().who, npcf::NET_UPDATE, 0, 1, 0);']
            return ['e.set_npc_f(e.npc().who, npcf::%s, %s, %s);' % ({'ai': 'AI', 'localAI': 'LOCAL_AI'}[mem[0]], mem[1], conv(rhs, 'float').code)]
        raise Bad('assignment to %s %s' % (kind, mem))


_simple = Unit.simple


def simple(self):
    """`simple` with the method-call targets (`Main.npc[j].SetDefaults(n)`, `Main.tile[x, y].lava(...)`)."""
    self.pending = None
    r = None
    save = self.i
    if self.pk() == 'Main' and self.pk(2) in ('npc', 'tile'):
        t = self.target()
        if t and t[0] == 'call':
            p = self.pending
            return self.event(p) if p.code.startswith('{') else [p.code + ';']
        self.i = save
    r = _simple(self)
    return r


Unit.simple = simple


def translate(lines, first, last, scope=None):
    """The Rust lines of the C# block whose braces are on lines first and last."""
    u = Unit(tokenize(lines, first, last), scope)
    try:
        return u.block()
    except (Bad, KeyError, ValueError) as ex:
        ln = u.t[min(u.i, len(u.t) - 1)][2]
        raise SystemExit('line %d: %s: %s\n  %s' % (ln + 1, type(ex).__name__, ex, lines[ln].strip()))


def condition(lines, ln, cond):
    pre = TOK
    toks, i = [], 0
    while cond[i:].strip():
        m = pre.match(cond, i)
        i = m.end()
        toks.append(('num', m.group(2), ln) if m.group(2) else ('id', m.group(3), ln) if m.group(3) else ('op', m.group(4), ln))
    u = Unit(toks)
    x = u.expr()
    if u.i != len(toks) or x.ty != 'bool':
        raise SystemExit('line %d: condition %s' % (ln + 1, cond))
    return x.code.replace('e.npc().ty', 't')


SIG = '(e: &mut impl HitEnv, hd: i32, dmg: f64)'


class Part:
    def __init__(self, p):
        self.p, self.units, self.dispatch = p, [], []


def chain(lines, part, branches, els_default=None):
    """The `if` / `else if` lines of consecutive branches of one chain (their bodies become unit functions)."""
    out = []
    for k, (cond, a, b) in enumerate(branches):
        name = 'l%d' % (a + 1)
        part.units.append((name, cond, a, b, translate(lines, a + 1, b)))
        out.append('%sif %s {' % ('' if k == 0 else '} else ', condition(lines, a, cond)))
        out.append('    %s(e, hd, dmg);' % name)
    return out


def fmt_unit(u, lines):
    name, cond, a, b, body = u
    text = '\n'.join(body)
    sig = 'e: &mut impl HitEnv, %s: i32, %s: f64' % ('hd' if re.search(r'\bhd\b', text) else '_hd', 'dmg' if re.search(r'\bdmg\b', text) else '_dmg')
    if len(cond) > 110:
        cond = cond[:107] + '...'
    return ['/// `%s` (pristine NPC.cs %d-%d).' % (cond, a + 1, b + 1), 'fn %s(%s) {' % (name, sig)] + ['    ' + l for l in body] + ['}', '']


def main():
    lines, a, b = G.load()
    stmts = G.parse(lines, a, b)
    parts = {p: Part(p) for p in range(3, 9)}
    run = {p: [] for p in parts}     # top-level statements wholly in the part
    cont = {p: [] for p in parts}    # the continuation of a chain begun in an earlier part
    for s in stmts:
        if s[0] != 'if':
            raise SystemExit('unexpected statement at line %d' % (s[1] + 1))
        _, br, els = s
        groups = {}
        for x in br:
            groups.setdefault(G.part_of(x[1], x[2]), []).append(x)
        if max(groups) < 3:
            continue
        first = min(groups)
        for p, g in groups.items():
            if p < 3:
                continue
            ls = chain(lines, parts[p], g)
            if p == first and els is None:
                run[p] += ls + ['}']
            elif p == first:
                run[p] += ls + ['    return true;', '}']  # the last chain: its `else` is the long chain
                if s is not stmts[-1]:
                    raise SystemExit('an else before the last statement')
            else:
                cont[p] += ls
        if els is None:
            continue
        inner = G.parse(lines, els[0] + 1, els[1])
        # The long chain, cut at the part boundaries: `if (59 ...)`, then `if (50) ... else if ...`.
        for st in inner:
            _, br, els2 = st
            groups = {}
            for x in br:
                groups.setdefault(G.part_of(x[1], x[2]), []).append(x)
            for p, g in groups.items():
                ls = chain(lines, parts[p], g)
                if p == min(groups):
                    run[p] += ls + ['    return true;', '}'] if len(br) == 1 else ls + ['} else {', '    return false;', '}', 'true']
                else:
                    cont[p] += ls
            if els2 is not None:
                p = G.part_of(*els2)
                if G.default_else(lines, els2) is None:
                    raise SystemExit('the default else changed')
                x = ('else', els2[0], els2[1])
                name = 'l%d' % (els2[0] + 1)
                parts[p].units.append((name, x[0], x[1], x[2], translate(lines, els2[0] + 1, els2[1])))
                cont[p] += ['} else {', '    %s(e, hd, dmg);' % name]
    files = {}
    for p, part in parts.items():
        lo, hi = next((l, h) for q, l, h in G.PARTS if q == p)
        o = ['// @generated by tools/gen-npc-hit-parts.py from pristine NPC.cs (HitEffect %d-%d); do not edit.' % (lo, hi),
             '//! Part a%d of `NPC.HitEffect` (pristine NPC.cs %d-%d), one function per branch in vanilla\'s order (plan 72, "10b-10a measure and split").'
             % (p, lo, hi),
             '#![allow(non_snake_case, unused_mut, unused_assignments, unused_variables, unused_parens, clippy::all)]', '', 'use super::*;', '']
        if cont[p]:
            what = 'the chain that starts at 522' if p == 3 else 'the last chain'
            o += ['/// This part\'s branches of %s: true when one matched.' % what, 'pub fn chain%s -> bool {' % SIG, '    let t = e.npc().ty;']
            tail = ['}', 'true'] if '} else {' in cont[p] else ['} else {', '    return false;', '}', 'true']
            o += ['    ' + l for l in cont[p] + tail] + ['}', '']
        if run[p]:
            last = p == 4
            doc = 'The chains of this part up to the long one\'s first branches: true when one of the last chain\'s matched.' if last else 'The chains that start and end in this part.'
            o += ['/// ' + doc, 'pub fn run%s%s {' % (SIG, ' -> bool' if last else ''), '    let t = e.npc().ty;'] + ['    ' + l for l in run[p]] + ['}', '']
        for u in part.units:
            o += fmt_unit(u, lines)
        if p == 5:
            ul = (ROOT / 'pristine/Terraria/Utils.cs').read_text(encoding='utf-8-sig').split('\n')
            i = [k for k, l in enumerate(ul) if l.strip() == 'public static void PoofOfSmoke(Vector2 position)']
            body = translate(ul, i[0] + 1, G.close_of(ul, i[0] + 1), {'position': 'vec'})
            o += ['/// `Utils.PoofOfSmoke(position)` (pristine Utils.cs %d).' % (i[0] + 1), 'pub fn poof_of_smoke(e: &mut impl HitEnv, position: V2) {'] \
                + ['    ' + l for l in body] + ['}', '']
        files[OUT / ('a%d.rs' % p)] = '\n'.join(o).rstrip() + '\n'
    if '--check' in sys.argv:
        bad = [f.name for f, t in files.items() if not f.exists() or f.read_text() != t]
        if bad:
            print('out of date: %s; run tools/gen-npc-hit-parts.py' % ', '.join(bad))
            sys.exit(1)
        print('a3.rs-a8.rs are up to date')
        return
    for f, t in files.items():
        f.write_text(t)
        print('wrote %s (%d lines)' % (f.relative_to(ROOT), t.count('\n')))


if __name__ == '__main__':
    main()
