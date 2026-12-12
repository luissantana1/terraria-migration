#!/usr/bin/env python3
"""Canonical draw lines of vanilla's in-world layers from a UI draw record (plan 70, 8c1).

Usage:
  ui-inworld-check.py <record.jsonl> [layer ...]

Prints the draw lines of each layer mark ("# <layer mark>", the DrawInterface method name) in record order, with the same
line formats as `ui-widget-check.py draws` (B, T, X, G). A batch's B line is written before the first call of that batch
inside the section. Without layer names, every section with draws is printed. Read only.
"""
import importlib.util
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
_spec = importlib.util.spec_from_file_location("uwc", os.path.join(HERE, "ui-widget-check.py"))
uwc = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(uwc)


def row_line(r, sampler, clip):
    if r.get("shape") == "text":
        units = bytes.fromhex(r["units"]).decode("utf-16-be", "surrogatepass") if "units" in r else r["text"]
        text = units.replace("\\", "\\\\").replace("\n", "\\n").replace("\r", "\\r").replace("\t", "\\t")
        return " ".join(["X", r["font"], text, "P" + uwc.f32(r["dst"][0]) + "," + uwc.f32(r["dst"][1]),
                         ",".join(str(int(v)) for v in r["color"]), uwc.f32(r["rot"]),
                         uwc.f32(r["origin"][0]) + "," + uwc.f32(r["origin"][1]),
                         uwc.f32(r["scale"][0]) + "," + uwc.f32(r["scale"][1]),
                         str(int(r["fx"])), uwc.f32(r["depth"]), uwc.BLEND.get(r["blend"], r["blend"]), sampler, clip])
    src = r["src"]
    size = r["tex_size"]
    if src is None:
        drawn = 1 if size[0] > 0 and size[1] > 0 else 0
    else:
        drawn = 1 if (src[2] > 0 and src[3] > 0) else 0
    if r["shape"].startswith("dstrect"):
        dst = "R" + ",".join(str(int(v)) for v in r["dst"])
    else:
        dst = "P" + uwc.f32(r["dst"][0]) + "," + uwc.f32(r["dst"][1])
    color = ",".join(str(int(v)) for v in r["color"])
    fields = ["T", r["tex"], "%dx%d" % (size[0], size[1]), "-" if src is None else uwc.rect(src), dst, color,
              uwc.f32(r["rot"]), uwc.f32(r["origin"][0]) + "," + uwc.f32(r["origin"][1]),
              uwc.f32(r["scale"][0]) + "," + uwc.f32(r["scale"][1]), str(int(r["fx"])), uwc.f32(r["depth"]),
              uwc.BLEND.get(r["blend"], r["blend"]), sampler, clip, str(drawn)]
    return " ".join(fields)


def sections(record_path, wanted):
    batches = uwc.read_batches(record_path + ".batch")
    bi = 0
    cur = None  # (batch row, test, scissor) of the open batch
    section = None
    out = []
    section_head = None
    entered = set()
    with open(record_path) as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            r = json.loads(line)
            if set(r) == {"layer"}:
                section = r["layer"]
                continue
            if "seq" not in r or "caller" not in r:
                continue
            while bi < len(batches) and batches[bi]["after_seq"] < r["seq"]:
                b = batches[bi]
                bi += 1
                test = bool(b["scissor_test"])
                cur = (bi, b, test, uwc.rect(b["scissor_begin"]) if test else "-")
            if section is None or (wanted and section not in wanted) or cur is None:
                continue
            idx, b, test, scissor = cur
            if (section, idx) not in entered:
                entered.add((section, idx))
                if section_head != section:
                    out.append("# " + section)
                    section_head = section
                out.append("B %s %s %d %s %s" % (uwc.BLEND.get(b["blend"], b["blend"]), uwc.sampler_name(b["sampler"]),
                                                 1 if test else 0, scissor, uwc.matrix_text(b["matrix"])))
            sampler = uwc.sampler_name(b["sampler"])
            out.append(row_line(r, sampler, scissor if test else "-"))
    return out


def main(argv):
    if len(argv) < 2:
        print(__doc__)
        return 2
    for line in sections(argv[1], set(argv[2:])):
        print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
