#!/usr/bin/env python3
"""Canonical text of vanilla's UI widget draws and layout (plan 70, 8b3a), for the widget check in `rust/crates/trs_ui/tests/widgets.rs`.

Usage:
  ui-widget-check.py draws <record.jsonl>     canonical draw lines (the record's sidecar `<record>.batch` is read too)
  ui-widget-check.py layout <run.out>         "layout ..." lines of the widget probe (prefix "[ui-widget] " removed)
  ui-widget-check.py textures <run.out>       "tex ..." lines of the widget probe

Canonical draw lines (the Rust test prints the same format from `trs_render::ui::UiBatch`):
  "# <mark>"                               a frame (the probe's DRAW_RECORD mark)
  "B <blend> <sampler> <test> <scissor> <matrix>"   a SpriteBatch.Begin, before the first draw after it
  "T <tex> <w>x<h> <src> <dst> <color> <rot> <origin> <scale> <fx> <depth> <blend> <sampler> <clip> <drawn>"   a texture draw
Floats are written as the 8 hex digits of their f32 bits; `-` is "none". The matrix of a batch is its 2x2 part and translation
(m11 m12 m21 m22 m41 m42 of XNA's row-major matrix). A batch's scissor is its scissor_begin when the test is on.
Limits: rows drawn outside any batch are listed with the sampler "-". Text rows are not written (the text port is 8b4).
"""
import json
import struct
import sys

BLEND = {"alpha": "alpha", "additive": "additive", "multiply": "multiply"}


def f32(x):
    return struct.pack(">f", float(x)).hex()


def sampler_name(s):
    return {"Point/Clamp": "Point/Clamp", "Linear/Clamp": "Linear/Clamp"}.get(s, s)


def rect(r):
    return "-" if r is None else ",".join(str(int(v)) for v in r)


def matrix_text(m):
    if m is None:
        return "-"
    return ",".join(f32(m[i]) for i in (0, 1, 4, 5, 12, 13))


def read_batches(path):
    rows = []
    try:
        with open(path) as f:
            for line in f:
                line = line.strip()
                if line:
                    rows.append(json.loads(line))
    except FileNotFoundError:
        pass
    return [r for r in rows if "batch" in r]


def draws(record_path):
    out = []
    batches = read_batches(record_path + ".batch")
    bi = 0
    cur = None  # the open batch's (sampler, clip) for the rows that follow it

    def emit_batch(b):
        test = bool(b["scissor_test"])
        scissor = rect(b["scissor_begin"]) if test else "-"
        out.append("B %s %s %d %s %s" % (BLEND.get(b["blend"], b["blend"]), sampler_name(b["sampler"]), 1 if test else 0,
                                          scissor, matrix_text(b["matrix"])))
        return (sampler_name(b["sampler"]), scissor if test else "-")

    with open(record_path) as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            r = json.loads(line)
            if "mark" in r:
                out.append("# " + r["mark"])
                continue
            if "layer" in r or "seq" not in r:
                continue
            while bi < len(batches) and batches[bi]["after_seq"] < r["seq"]:
                cur = emit_batch(batches[bi])
                bi += 1
            # Text rows (DrawBorderString* and DrawString, plan 70 8b3b slice 3) have no source texture. Empty text draws
            # nothing; the port has no glyphs yet (8b4), so non-empty text is listed for a mismatch to show.
            if r.get("shape") == "text":
                if r["text"] != "":
                    out.append("X " + r["text"])
                continue
            sampler, clip = cur if cur is not None else ("-", "-")
            src = r["src"]
            size = r["tex_size"]
            # A source with no area draws nothing (the port lists the call with drawn 0).
            if src is None:
                drawn = 1 if size[0] > 0 and size[1] > 0 else 0
            else:
                drawn = 1 if (src[2] > 0 and src[3] > 0) else 0
            if r["shape"].startswith("dstrect"):
                dst = "R" + ",".join(str(int(v)) for v in r["dst"])
            else:
                dst = "P" + f32(r["dst"][0]) + "," + f32(r["dst"][1])
            color = ",".join(str(int(v)) for v in r["color"])
            fields = [
                "T", r["tex"], "%dx%d" % (size[0], size[1]), "-" if src is None else rect(src), dst, color,
                f32(r["rot"]), f32(r["origin"][0]) + "," + f32(r["origin"][1]),
                f32(r["scale"][0]) + "," + f32(r["scale"][1]), str(int(r["fx"])), f32(r["depth"]),
                BLEND.get(r["blend"], r["blend"]), sampler, clip, str(drawn),
            ]
            out.append(" ".join(fields))
    return out


def probe_lines(path, prefix):
    with open(path) as f:
        for line in f:
            if line.startswith(prefix):
                yield line[len(prefix):].rstrip("\n")


def main(argv):
    if len(argv) != 3 or argv[1] not in ("draws", "layout", "textures"):
        print(__doc__, file=sys.stderr)
        return 2
    mode, path = argv[1], argv[2]
    if mode == "draws":
        print("\n".join(draws(path)))
    else:
        kind = "layout " if mode == "layout" else "tex "
        print("\n".join(l for l in probe_lines(path, "[ui-widget] ") if l.startswith(kind)))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
