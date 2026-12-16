#!/usr/bin/env python3
"""Packs the Mono sort keys (tools/culture-collation/CollationDump.cs output) into culture_collation.bin.

A sort key is L1 01 L2 01 L3 01 L4 01 L5 00 (weights never contain 01, except five combining kana marks whose extra 01 is
put in L2). A string's key is the level-wise concatenation of its characters' levels (checked against 360000 random pairs
of the real `String.CompareTo`, see trs_ui/src/culture_collation.rs).

Layout (little endian):
  "TRSC" u32 version(1)
  base_l1: u16 x 65536   (the L1 weight pair of a simple char; 0xFFFE = no L1; 0xFFFF = see the base exceptions)
  u32 n, n x (u16 cp, u8 l2, u8 l3)          simple chars with an L2 or L3 weight
  u32 n, n x (u16 cp, 5 x (u8 len, bytes))   base exceptions (not simple)
  u8 ncultures, each:
    u8 namelen, name, u32 dense_start, u32 dense_end (inclusive; start>end = none), u16 x (end-start+1) dense L1 pairs
    u32 n, n x (u16 cp, 5 x (u8 len, bytes)) overrides (win over dense)
  u32 n, n x (u16 weight, u16 vowel)         the prolonged sound mark U+30FC rule
"""
import collections, struct, sys

dump, long_txt, out = sys.argv[1:4]
CULTURES = ['en-US', 'de-DE', 'it-IT', 'fr-FR', 'es-ES', 'ru-RU', 'zh-Hans', 'pt-BR', 'pl-PL', 'ja-JP', 'ko-KR', 'zh-Hant']

def parse(k):
    b = bytes.fromhex(k.replace('-', ''))
    assert b[-1] == 0
    parts = b[:-1].split(b'\x01')
    if len(parts) > 5:
        parts = [parts[0], b'\x01' * (len(parts) - 5), parts[-3], parts[-2], parts[-1]]
    assert len(parts) == 5, k
    return tuple(parts)

d = collections.defaultdict(dict)
for line in open(dump):
    c, cp, k = line.rstrip('\n').split('\t')
    d[c][int(cp, 16)] = parse(k)

def simple(t):
    return len(t[0]) in (0, 2) and len(t[1]) <= 1 and len(t[2]) <= 1 and t[3] == b'' and t[4] == b''

def full(cp, t):
    o = struct.pack('<H', cp)
    for x in t:
        assert len(x) < 256
        o += bytes([len(x)]) + x
    return o

base = d['en-US']
base_l1 = [0] * 65536
l2l3, exc = [], []
for cp in sorted(base):
    t = base[cp]
    if simple(t):
        w = struct.unpack('>H', t[0])[0] if t[0] else 0xFFFE
        assert w < 0xFFFE or not t[0]
        base_l1[cp] = w
        if t[1] or t[2]:
            l2l3.append((cp, t[1][0] if t[1] else 0, t[2][0] if t[2] else 0))
    else:
        base_l1[cp] = 0xFFFF
        exc.append(full(cp, t))
base_l1[0xD800:0xE000] = [0xFFFE] * 0x800  # surrogates: the Rust side gives them the Mono unassigned weights.

o = b'TRSC' + struct.pack('<I', 1)
o += struct.pack('<65536H', *base_l1)
o += struct.pack('<I', len(l2l3)) + b''.join(struct.pack('<HBB', *e) for e in l2l3)
o += struct.pack('<I', len(exc)) + b''.join(exc)
o += bytes([len(CULTURES)])
for cn in CULTURES:
    diff = [cp for cp in sorted(base) if d[cn][cp] != base[cp]]
    dense = {}
    ovr = []
    for cp in diff:
        t = d[cn][cp]
        if 0x4E00 <= cp <= 0x9FA5 and len(t[0]) == 2 and not any(t[1:]):
            dense[cp] = struct.unpack('>H', t[0])[0]
        else:
            ovr.append(full(cp, t))
    if dense:
        lo, hi = min(dense), max(dense)
        # unchanged chars inside the range keep their base weight (L1 of a simple CJK char)
        arr = [dense.get(cp, struct.unpack('>H', base[cp][0])[0]) for cp in range(lo, hi + 1)]
        # a char of the range in the overrides must not be shadowed by a stale dense value: overrides win at lookup.
    else:
        lo, hi, arr = 1, 0, []
    nm = cn.encode()
    o += bytes([len(nm)]) + nm + struct.pack('<II', lo, hi) + struct.pack('<%dH' % len(arr), *arr)
    o += struct.pack('<I', len(ovr)) + b''.join(ovr)

V = {}
for line in open(long_txt):
    c, cp, k = line.rstrip('\n').split('\t')
    L1 = bytes.fromhex(k.replace('-', '')).split(b'\x01')[0]
    if len(L1) == 4:
        V.setdefault(L1[:2], L1[2:4])
o += struct.pack('<I', len(V)) + b''.join(struct.pack('<HH', struct.unpack('>H', a)[0], struct.unpack('>H', b)[0]) for a, b in sorted(V.items()))
open(out, 'wb').write(o)
print('wrote', out, len(o), 'bytes;', len(exc), 'base exceptions;', len(l2l3), 'l2/l3 entries;', len(V), 'prolong entries')
