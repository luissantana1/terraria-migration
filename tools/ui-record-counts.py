#!/usr/bin/env python3
"""Per-layer draw and text counts of a UI draw record (plan 70, 8a; `DRAW_RECORD` from the UI_RECORD probe).

    tools/ui-record-counts.py <record.jsonl>

A record is JSON lines: layer marks `{"layer": "<name>"}` (one per DrawInterface method; nested marks start a new section),
sprite draws (`shape` other than text) and text draws (`"shape": "text"`). Prints one line per section with its draws and text
lines, then the totals. Read only; the record itself is gitignored (reports/).
"""
import collections
import json
import sys


def main(path):
    section = "(before any layer)"
    counts = collections.OrderedDict()
    totals = collections.Counter()
    with open(path, encoding="utf-8") as f:
        for line in f:
            rec = json.loads(line)
            if set(rec) == {"layer"}:
                section = rec["layer"]
                counts.setdefault(section, [0, 0])
                continue
            if "mark" in rec:
                continue
            kind = 1 if rec.get("shape") == "text" else 0
            counts.setdefault(section, [0, 0])
            counts[section][kind] += 1
            totals["text" if kind else "draw"] += 1
    for name, (draws, texts) in counts.items():
        if draws or texts:
            print(f"{name}: draws={draws} text={texts}")
    print(f"sections={len(counts)} draws={totals['draw']} text={totals['text']}")
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 2:
        print(__doc__, file=sys.stderr)
        sys.exit(2)
    sys.exit(main(sys.argv[1]))
