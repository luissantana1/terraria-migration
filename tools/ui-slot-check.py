#!/usr/bin/env python3
"""Test data for rust/crates/trs_ui/tests/slots_hotbar1.rs (plan 70, 8d1a1), from one vanilla UI_STATE=hotbar1 run folder.

Usage: ui-slot-check.py <run-folder> <out-dir> [state]   (e.g. reports/tmp-8/ui-hotbar1-a1 rust/crates/trs_ui/tests/data hotbar1)

Writes three files into <out-dir> (existing files are replaced), named by the state (default hotbar1):
  slots_<state>_fixture.txt  the [slot-fixture] and [slot-client] lines of run.out (the probe's inputs, read as data)
  slots_<state>_hotbar.txt   the canonical draw lines of DrawInterface_30_Hotbar (tools/ui-inworld-check.py, as the other checks)
  slots_<state>_assets.txt   one line per texture the section draws: `name width height` (the sizes the record gives)
Read only on the run folder. The rec.jsonl of a run and its .batch are the vanilla record; the b1 run is cmp-equal to a1.
"""
import importlib.util
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


def main():
    if len(sys.argv) not in (3, 4):
        print(__doc__)
        return 2
    run, out = sys.argv[1], sys.argv[2]
    state = sys.argv[3] if len(sys.argv) == 4 else "hotbar1"
    rec = os.path.join(run, "rec.jsonl")
    fixture = [l.rstrip("\n") for l in open(os.path.join(run, "run.out"), encoding="utf-8", errors="replace")
               if l.startswith("[slot-fixture]") or l.startswith("[slot-client]")]
    if len(fixture) != 11:
        print("expected 10 [slot-fixture] and 1 [slot-client] lines, found %d" % len(fixture))
        return 1
    with open(os.path.join(out, "slots_%s_fixture.txt" % state), "w", encoding="utf-8") as f:
        f.write("\n".join(fixture) + "\n")
    canon = subprocess.run([sys.executable, os.path.join(HERE, "ui-inworld-check.py"), rec, "DrawInterface_30_Hotbar"],
                           check=True, capture_output=True, text=True).stdout
    with open(os.path.join(out, "slots_%s_hotbar.txt" % state), "w", encoding="utf-8") as f:
        f.write(canon)
    sizes = {}
    for line in open(rec, encoding="utf-8"):
        line = line.strip()
        if not line:
            continue
        r = json.loads(line)
        if "tex" in r and "tex_size" in r:
            sizes.setdefault(r["tex"], r["tex_size"])
    names = []
    for line in canon.splitlines():
        if line.startswith("T "):
            names.append(line.split()[1])
    with open(os.path.join(out, "slots_%s_assets.txt" % state), "w", encoding="utf-8") as f:
        for n in sorted(set(names)):
            f.write("%s %d %d\n" % (n, sizes[n][0], sizes[n][1]))
    print("wrote 3 files to %s (%d texture names, %d canonical lines)" % (out, len(set(names)), len(canon.splitlines())))
    return 0


if __name__ == "__main__":
    sys.exit(main())
