#!/usr/bin/env python3
"""Plan 74: prints the pass results a .wld file carries: number, name, random fingerprint (hex) or `skipped`, and last the world hash."""
import json
import sys

d = open(sys.argv[1], 'rb').read()
i = d.find(b'"GenPassResults"')
if i < 0:
    sys.exit('no manifest in the file')
m = json.JSONDecoder().raw_decode(d[d.rfind(b'{', 0, i):].decode('utf8', 'replace'))[0]['GenPassResults']
m = m['$values'] if isinstance(m, dict) else m
for n, p in enumerate(m, 1):
    print(n, p['Name'], 'skipped' if p['Skipped'] else '%08X' % (p['RandNext'] & 0xffffffff), sep='\t')
print('hash', '%08X' % (m[-1]['Hash'] or 0), sep='\t')
