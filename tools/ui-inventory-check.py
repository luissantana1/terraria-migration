#!/usr/bin/env python3
"""Test data for rust/crates/trs_ui/tests/inventory_layer.rs (plan 70, 8d1b1), from one vanilla UI_STATE=<state> run folder.

Usage: ui-inventory-check.py <run-folder> <out-dir> <tag>     (e.g. reports/tmp-8d1b1-inv/ui-invgrid-a1 rust/crates/trs_ui/tests/data inv_invgrid)

Writes three files into <out-dir> (existing files are replaced):
  <tag>_fixture.txt  the [inv-...] lines of run.out (the inputs, read as data)
  <tag>_canon.txt    the draw lines of each inventory section, one section per record mark, in record order:
                     `F <mark>` (DrawInventoryGrid, DrawInventoryAmmo or DrawTrashItemSlot), then the B, T, X and G lines of
                     ui-inworld-check.py (same line formats)
  <tag>_assets.txt   one line per texture the sections draw: `name width height` (the sizes the record gives)
Read only on the run folder. Each section is cut at the next layer mark (the mark is the probe's DrawRecorder.Layer name).
"""
import importlib.util
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
_spec = importlib.util.spec_from_file_location("uic", os.path.join(HERE, "ui-inworld-check.py"))
uic = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(uic)
uwc = uic.uwc

MARKS = ("DrawInventoryGrid", "DrawInventoryAmmo", "DrawTrashItemSlot")


def segments(record_path):
    """[(mark, [lines])] for every inventory section, in record order."""
    batches = uwc.read_batches(record_path + ".batch")
    bi = 0
    cur = None
    segs = []
    section = None
    entered = set()
    with open(record_path) as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            r = json.loads(line)
            if set(r) == {"layer"}:
                section = r["layer"]
                if section in MARKS:
                    segs.append((section, []))
                continue
            if "seq" not in r or "caller" not in r:
                continue
            while bi < len(batches) and batches[bi]["after_seq"] < r["seq"]:
                b = batches[bi]
                bi += 1
                test = bool(b["scissor_test"])
                cur = (bi, b, test, uwc.rect(b["scissor_begin"]) if test else "-")
            if section not in MARKS or cur is None or not segs:
                continue
            idx, b, test, scissor = cur
            out = segs[-1][1]
            if (len(segs), idx) not in entered:
                entered.add((len(segs), idx))
                out.append("B %s %s %d %s %s" % (uwc.BLEND.get(b["blend"], b["blend"]), uwc.sampler_name(b["sampler"]),
                                                 1 if test else 0, scissor, uwc.matrix_text(b["matrix"])))
            sampler = uwc.sampler_name(b["sampler"])
            out.append(uic.row_line(r, sampler, scissor if test else "-"))
    return segs


def main():
    if len(sys.argv) != 4:
        print(__doc__)
        return 2
    run, out, tag = sys.argv[1], sys.argv[2], sys.argv[3]
    rec = os.path.join(run, "rec.jsonl")
    fixture = [l.rstrip("\n") for l in open(os.path.join(run, "run.out"), encoding="utf-8", errors="replace")
               if l.startswith("[inv-")]
    if not fixture:
        print("no [inv-...] lines in %s/run.out" % run)
        return 1
    segs = segments(rec)
    if not segs:
        print("no inventory sections in %s" % rec)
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
