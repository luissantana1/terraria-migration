#!/usr/bin/env python3
"""Plan 74, 15-9b: compares two .wld files of the same seed and choices: every section after the header byte for byte (tiles, chests, signs,
people, tile entities, pressure plates, town, bestiary, powers), and the header from the world's size on. The name, the seed's text, the ids,
the dates and the time each pass took differ from world to world and are left out. Usage: world-file-compare.py A.wld B.wld   Exit 0: the same."""
import re, struct, sys

def read(path):
    b = open(path, 'rb').read()
    n = struct.unpack_from('<h', b, 24)[0]
    at = list(struct.unpack_from(f'<{n}i', b, 26))
    p = at[0]
    def text():
        nonlocal p
        size = shift = 0
        while True:
            c = b[p]; p += 1; size |= (c & 127) << shift; shift += 7
            if c < 128: break
        s = b[p:p + size].decode(); p += size
        return s
    name, seed = text(), text()
    p += 8 + 16 + 4            # generator version, unique id, world id
    return b, at, p, name, seed

a, b = read(sys.argv[1]), read(sys.argv[2])
bad = 0


def parts(f):
    """The header without the two dates, and the report of the passes without the milliseconds each took."""
    h = f[0][f[2]:f[1][1]]
    m = h.index(b'{"GenPassResults"')
    size, n = len(h) - m, 0
    while size: size >>= 7; n += 1
    h, report = bytearray(h[:m - n]), re.sub(rb'"(DurationMs|GenTimeMs)":\d+', b'', h[m:])
    return h, report

(ha, ra), (hb, rb) = parts(a), parts(b)
d = [i for i in range(min(len(ha), len(hb))) if ha[i] != hb[i] and not 36 <= i < 52]
print(f'{a[3]!r} seed {a[4]!r} | {b[3]!r} seed {b[4]!r}')
print(f'header: {len(ha)} and {len(hb)} bytes, {len(d)} differ {d[:40]}; report of the passes', 'same' if ra == rb else 'DIFFERENT')
bad += len(ha) != len(hb) or bool(d) or ra != rb
for i in range(1, len(a[1]) - 1 if len(a[1]) == len(b[1]) else 0):
    x, y = a[0][a[1][i]:a[1][i + 1]], b[0][b[1][i]:b[1][i + 1]]
    print(f'section {i}: {len(x)} bytes', 'same' if x == y else 'DIFFERENT'); bad += x != y
sys.exit(bad != 0 or len(a[1]) != len(b[1]))
