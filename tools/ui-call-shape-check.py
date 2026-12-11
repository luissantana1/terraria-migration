#!/usr/bin/env python3
"""Checks that the UI recorder's rows (plan 70, 8a: `DrawRecorder.cs`, `tools/rewriter --mode ui-record`) have the shape
of `trs_render::ui::UiCall` (plan 70, 8b1), and joins each row to its SpriteBatch (plan 70, 8b2 slice 1: the batch probe's
sidecar `<record>.batch`), so each call is checked with the sampler, the scissor and the matrix of the batch it was drawn in.

Usage: ui-call-shape-check.py <record.jsonl> [more.jsonl ...]

Each texture row maps to `UiCall::Texture`: tex (texture), tex_size, src (null or [x, y, w, h]), dst (`pos` shapes: [x, y];
`dstrect` shapes: [x, y, w, h]), color ([r, g, b, a] bytes), rot, origin, scale ([sx, sy]), fx (XNA SpriteEffects bits), depth,
blend. Each text row maps to `UiCall::Text`: font, text, dst ([x, y]), color, rot, origin, scale, fx, depth, blend.

The sidecar `<record>.batch` (when present, written by DrawBatchProbe in csharp/spike/headless/DrawRecordProbe.cs) has one row per
SpriteBatch.Begin (`batch`, `after_seq`, `blend`, `sampler` as Filter/AddressU, `scissor_test`, `scissor_begin`, `matrix` as the
16 row-major values) and one per End (`batch_end`, `after_seq`, `scissor_end`). A draw row with seq s belongs to the latest Begin
whose after_seq is below s and whose End has not come yet (End rows sort before Begin rows that share their after_seq).

Checks (exit status 1 on a mismatch):
- every row has the keys and vector lengths of its UiCall variant;
- a row inside a batch has the batch's blend (`blend` must equal the batch's blend);
- the matrix of each batch is a similarity (uniform scale, rotation, translation: what `UiBatch::begin` accepts). A batch with
  another matrix is reported as a STOP case (plan 70, 8b2), not a mismatch;
- the sampler is one the port has (`Point/Clamp`, `Linear/Clamp`); other samplers are reported.
Reported, not checked: rows drawn outside any batch (counted), and the scissor per batch (counted, with the scissor_end).
"""
import bisect
import collections
import json
import os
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


def is_similarity(m):
    """m: the 16 row-major values (M11..M44). Uniform scale, rotation, translation, no perspective."""
    a, b = m[0], m[1]
    return (abs(m[5] - a) < 1e-6 and abs(m[4] + b) < 1e-6 and m[2] == 0 and m[3] == 0 and m[6] == 0 and m[7] == 0
            and m[8] == 0 and m[9] == 0 and abs(m[10] - 1) < 1e-6 and m[11] == 0 and m[14] == 0 and m[15] == 1)


def read_batches(path):
    """The batch events of a sidecar, sorted: (after_seq, order, kind, row). End sorts before Begin at the same seq."""
    events = []
    if not os.path.exists(path):
        return None
    with open(path, encoding="utf-8", errors="replace") as f:
        for line in f:
            line = line.strip()
            if not line.startswith("{"):
                continue
            row = json.loads(line)
            if "batch" in row:
                events.append((row["after_seq"], 1, "begin", row))
            elif "batch_end" in row:
                events.append((row["after_seq"], 0, "end", row))
    events.sort(key=lambda e: (e[0], e[1]))
    return events


def main(paths):
    counts = collections.Counter()
    bad = []
    stops = []
    unbatched = 0
    batch_stats = collections.Counter()
    for path in paths:
        events = read_batches(path + ".batch")
        if events is None:
            print("%s: no batch sidecar (rows not joined)" % path)
        else:
            print("%s: %d batch events" % (path, len(events)))
        keys = [e[0] for e in events] if events else []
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
                if events:
                    # the events with after_seq below this row's seq have happened
                    i = bisect.bisect_left(keys, row["seq"])
                    cur = None
                    for ev in events[:i]:
                        if ev[2] == "begin":
                            cur = ev[3]
                        else:
                            cur = None
                    if cur is None:
                        unbatched += 1
                    else:
                        if row["blend"] != cur["blend"]:
                            bad.append((path, n, "blend %s in a batch whose blend is %s" % (row["blend"], cur["blend"])))
                        batch_stats["sampler " + cur["sampler"]] += 1
                        batch_stats["scissor_test " + str(cur["scissor_test"]).lower()] += 1
                        if not is_similarity(cur["matrix"]):
                            stops.append((path, n, cur["batch"], cur["matrix"]))
                        else:
                            batch_stats["similarity matrix"] += 1
    total = sum(counts.values())
    for shape, c in counts.most_common():
        print("%6d  %s" % (c, shape))
    print("rows %d, mismatches %d" % (total, len(bad)))
    if any(os.path.exists(p + ".batch") for p in paths):
        print("joined to batches: %s; rows outside any batch: %d" % (dict(batch_stats), unbatched))
        print("non-similarity batches (STOP case for plan 70, 8b2; not a mismatch): %d" % len(stops))
        for path, n, b, m in stops[:10]:
            print("  STOP %s:%d batch %d matrix %s" % (path, n, b, m))
    for path, n, why in bad[:20]:
        print("MISMATCH %s:%d %s" % (path, n, why))
    return 1 if bad else 0


if __name__ == "__main__":
    if len(sys.argv) < 2:
        print(__doc__)
        sys.exit(2)
    sys.exit(main(sys.argv[1:]))
