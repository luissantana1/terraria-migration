#!/usr/bin/env python3
"""Cuts a tick range out of tools/capture/arena.script into a short script (plans/72 round 8): the arena build, the key pulse that starts the host
alignment, the horseshoe, then the lines of [FROM, TO] shifted so FROM becomes tick 110. usage: trim-arena-script.py FROM TO OUT"""
import sys
src, a, b, out = 'tools/capture/arena.script', int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
lines = ['0 arena', '30 key a down', '31 key a up', '99 equip 4 158']
for l in open(src):
    w = l.split()
    if not w or l.startswith('#') or not w[0].isdigit() or int(w[0]) < 100 and w[1] != 'end':
        continue
    t = int(w[0])
    if w[1] == 'end' or t < a or t > b:
        continue
    lines.append(str(t - a + 110) + ' ' + ' '.join(w[1:]))
lines.append(str(b - a + 140) + ' end')
open(out, 'w').write('\n'.join(lines) + '\n')
