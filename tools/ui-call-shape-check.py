#!/usr/bin/env python3
"""Checks that the UI recorder's rows (plan 70, 8a: `DrawRecorder.cs`, `tools/rewriter --mode ui-record`) have the shape
of `trs_render::ui::UiCall` (plan 70, 8b1), so the layer can be compared call by call.

Usage: ui-call-shape-check.py <record.jsonl> [more.jsonl ...]

Each texture row maps to `UiCall::Texture`: tex (texture), tex_size, src (null or [x, y, w, h]), dst (`pos` shapes: [x, y];
`dstrect` shapes: [x, y, w, h]), color ([r, g, b, a] bytes), rot, origin, scale ([sx, sy]), fx (XNA SpriteEffects bits), depth,
blend. Each text row maps to `UiCall::Text`: font, text, dst ([x, y]), color, rot, origin, scale, fx, depth, blend.
Fields the layer keeps but the recorder does not log (sampler, clip, matrix) are reported, not checked.
Exit status 1 on any row that does not match.
"""
import collections
import json
import sys

TEXTURE_SHAPES = {
    "pos": "pos",
    "pos+src": "pos",
    "pos+src+rot+origin+fscale": "pos",
    "pos+src+rot+origin+vscale": "pos",
    "dstrect": "rect",
    "dstrect+src": "rect",
    "dstrect+src+rot+origin": "rect",
}
TEXTURE_KEYS = {"seq", "caller", "shape", "tex", "tex_size", "src", "dst", "rot", "origin", "scale", "color", "fx", "depth", "blend", "shader"}
TEXTURE_OPTIONAL = {"corners"}  # vertex colours (XNA VertexColors); the UI draws never set them
TEXT_KEYS = {"seq", "caller", "shape", "font", "text", "dst", "color", "rot", "origin", "scale", "fx", "depth", "blend"}
BLENDS = {"alpha", "additive", "multiply"}  # `multiply` is Main._multiplyBlendState: trs_render::Blend::ReverseSubtract


def check_row(row):
    """Returns None when the row fits, else a reason."""
    if row.get("shape") == "text":
        if set(row) != TEXT_KEYS:
            return "text keys %s" % sorted(set(row) ^ TEXT_KEYS)
        if len(row["dst"]) != 2 or len(row["color"]) != 4 or len(row["origin"]) != 2 or len(row["scale"]) != 2:
            return "text vector length"
    else:
        if not TEXTURE_KEYS <= set(row) <= TEXTURE_KEYS | TEXTURE_OPTIONAL:
            return "texture keys %s" % sorted(set(row) ^ TEXTURE_KEYS)
        if row["shader"] != 0:
            return "shader %r (the UI draws no dye pass)" % row["shader"]
        kind = TEXTURE_SHAPES.get(row["shape"])
        if kind is None:
            return "unknown shape %r" % row["shape"]
        if kind == "pos" and len(row["dst"]) != 2:
            return "pos dst length %d" % len(row["dst"])
        if kind == "rect" and len(row["dst"]) != 4:
            return "rect dst length %d" % len(row["dst"])
        if row["src"] is not None and len(row["src"]) != 4:
            return "src length"
        if len(row["color"]) != 4 or len(row["origin"]) != 2 or len(row["scale"]) != 2 or len(row["tex_size"]) != 2:
            return "vector length"
    if row["blend"] not in BLENDS:
        return "blend %r" % row["blend"]
    return None


def main(paths):
    counts = collections.Counter()
    bad = []
    for path in paths:
        with open(path, encoding="utf-8", errors="replace") as f:
            for n, line in enumerate(f, 1):
                line = line.strip()
                if not line.startswith("{"):
                    continue
                row = json.loads(line)
                if set(row) == {"layer"}:
                    continue
                counts[row.get("shape")] += 1
                why = check_row(row)
                if why:
                    bad.append((path, n, why))
    total = sum(counts.values())
    for shape, c in counts.most_common():
        print("%6d  %s" % (c, shape))
    print("rows %d, mismatches %d" % (total, len(bad)))
    print("not logged by the recorder (kept by UiCall, checked in 8b2): sampler, clip, matrix")
    for path, n, why in bad[:20]:
        print("MISMATCH %s:%d %s" % (path, n, why))
    return 1 if bad else 0


if __name__ == "__main__":
    if len(sys.argv) < 2:
        print(__doc__)
        sys.exit(2)
    sys.exit(main(sys.argv[1:]))
