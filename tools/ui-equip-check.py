#!/usr/bin/env python3
"""Test data for rust/crates/trs_ui/tests/equip_page.rs (plan 70, 8d1b2), from one vanilla UI_STATE=<state> run folder.

Usage: ui-equip-check.py <run-folder> <out-dir> <tag>     (e.g. reports/tmp-8d1b2/ui-eqhide-a rust/crates/trs_ui/tests/data eq_eqhide)

Writes three files into <out-dir> (existing files are replaced), the same formats as tools/ui-inventory-check.py:
  <tag>_fixture.txt  the [eq-...] lines of run.out (the inputs, read as data)
  <tag>_canon.txt    the draw lines of each equipment section, one section per record mark (DrawEquipArmour, DrawEquipMisc),
                     in record order: `F <mark>`, then the B, T, X and G lines of ui-inworld-check.py
  <tag>_assets.txt   one line per texture the sections draw: `name width height`
Read only on the run folder. The sections are cut at the next layer mark.
"""
import importlib.util
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
_spec = importlib.util.spec_from_file_location("uic_inv", os.path.join(HERE, "ui-inventory-check.py"))
uic_inv = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(uic_inv)
uic_inv.MARKS = ("DrawEquipArmour", "DrawEquipMisc", "DrawInterface_38_MouseCarriedObject")


def main():
    if len(sys.argv) != 4:
        print(__doc__)
        return 2
    run, out, tag = sys.argv[1], sys.argv[2], sys.argv[3]
    rec = os.path.join(run, "rec.jsonl")
    fixture = [l.rstrip("\n") for l in open(os.path.join(run, "run.out"), encoding="utf-8", errors="replace")
               if l.startswith("[eq-")]
    if not fixture:
        print("no [eq-...] lines in %s/run.out" % run)
        return 1
    segs = uic_inv.segments(rec)
    if not segs:
        print("no equipment sections in %s" % rec)
        return 1
    with open(os.path.join(out, tag + "_fixture.txt"), "w", encoding="utf-8") as f:
        f.write("\n".join(fixture) + "\n")
    canon_lines = []
    names = set()
    for label, lines in segs:
        canon_lines.append("F " + label)
        canon_lines.extend(lines)
        for l in lines:
            if l.startswith("T "):
                names.add(l.split()[1])
    with open(os.path.join(out, tag + "_canon.txt"), "w", encoding="utf-8") as f:
        f.write("\n".join(canon_lines) + "\n")
    sizes = {}
    for line in open(rec, encoding="utf-8"):
        line = line.strip()
        if not line:
            continue
        r = json.loads(line)
        if "tex" in r and "tex_size" in r:
            sizes.setdefault(r["tex"], r["tex_size"])
    with open(os.path.join(out, tag + "_assets.txt"), "w", encoding="utf-8") as f:
        for n in sorted(names):
            f.write("%s %d %d\n" % (n, sizes[n][0], sizes[n][1]))
    print("wrote 3 files for %s: %d sections, %d canonical lines, %d textures" % (tag, len(segs), len(canon_lines), len(names)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
