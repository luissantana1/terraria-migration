#!/usr/bin/env python3
"""Generates rust/crates/trs_world/src/draw/flame_tables.rs from vanilla's TileDrawing.cs: `GetTileFlameData` (the hanging tiles and the
newer furniture styles) and the per-style loops of `DrawSingleTile_Flames` for the standing tiles (Flame_1, _2 and _4).
usage: tools/gen-tile-flames.py [--check]"""
import os, re, sys

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
SRC = os.path.join(ROOT, "pristine/Terraria/GameContent/Drawing/TileDrawing.cs")
OUT = os.path.join(ROOT, "rust/crates/trs_world/src/draw/flame_tables.rs")
text = open(SRC, encoding="utf-8-sig").read()


def method(sig):
    a = text.index(sig)
    i = text.index("{", a)
    return text[i:close(text, i) + 1]


def close(s, i):
    depth = 0
    for k in range(i, len(s)):
        if s[k] == "{":
            depth += 1
        elif s[k] == "}":
            depth -= 1
            if depth == 0:
                return k
    raise SystemExit("unbalanced braces")


def switch_at(s, a):
    """The groups of the switch that starts at or after `a`: a list of (labels, body); a label is an int or None (default)."""
    i = s.index("{", s.index("switch", a))
    body = s[i + 1:close(s, i)]
    groups, labels, k, start = [], [], 0, None
    pat = re.compile(r"\s*(?:case (\d+)|(default)):")
    while k < len(body):
        m = pat.match(body, k)
        if m:
            if start is not None:
                groups.append((labels, body[start:k]))
                labels, start = [], None
            labels.append(int(m.group(1)) if m.group(1) else None)
            k = m.end()
            continue
        if start is None:
            start = k
        k = close(body, k) + 1 if body[k] == "{" else k + 1
    if start is not None:
        groups.append((labels, body[start:]))
    return groups


NAMED = {"FallenStar": "FallenStar", "Hallowed": "Hallowed", "Cloud": "Cloud", "Librarian": "Pulse", "Forbidden": "Pulse", "Boulder": "Pulse"}


def colour(expr):
    m = re.fullmatch(r"new Color\((\d+), (\d+), (\d+), (\d+)\)", expr)
    if m:
        return "Rgba([%s])" % ", ".join(m.groups())
    m = re.fullmatch(r"Get(\w+)FurnitureFlameColor\(\)", expr)
    if m:
        return NAMED[m.group(1)]
    if expr.startswith("new Color(Utils.RandomInt(ref seed2, 90, 111)"):
        return "Random"
    raise SystemExit("colour not understood: " + expr)


def f(v):
    return v if "." in v else v + ".0"


def row(count, col, x, y, mult, add):
    return "Some(Flame { count: %s, color: %s, x: (%s, %s), y: (%s, %s), mult: (%s, %s), add: %s })" % (count, col, *x, *y, f(mult[0]), f(mult[1]), str(add).lower())


def data_row(body):
    """One case of GetTileFlameData: assignments to `result`."""
    v = dict(re.findall(r"result\.(\w+) = ([^;]+);", body))
    count = v.get("flameCount", "0")
    if count == "0":
        return "None"
    n = lambda k: v.get(k, "0").rstrip("f")
    return row(count, colour(v["flameColor"]), (n("flameRangeXMin"), n("flameRangeXMax")), (n("flameRangeYMin"), n("flameRangeYMax")), (n("flameRangeMultX"), n("flameRangeMultY")), False)


def loop_row(body, num):
    """One case of DrawSingleTile_Flames: a loop of draws, one draw, or a call of GetTileFlameData."""
    add = "drawData.tileFrameX + drawData.addFrX" in body
    if "GetTileFlameData" in body:
        return "data(%d, style).map(|f| Flame { add: %s, ..f })" % (num, str(add).lower())
    rolls = re.findall(r"\(float\)Utils\.RandomInt\(ref seed2, (-?\d+), (-?\d+)\) \* ([\d.]+)f", body)
    col = re.search(r"drawData\.tileHeight\), (new Color\(.*?\)), _zero", body).group(1)
    m = re.search(r"for \(int \w+ = 0; \w+ < (\d+);", body)
    if not rolls:
        assert m is None
        return row("1", colour(col), ("0", "0"), ("0", "0"), ("0", "0"), add)
    assert len(rolls) == 2, body
    (x0, x1, mx), (y0, y1, my) = rolls
    return row(m.group(1) if m else "1", colour(col), (x0, x1), (y0, y1), (mx, my), add)


def pattern(labels):
    return "_" if None in labels else " | ".join(map(str, labels))


def arms(rows):
    return "".join("            %s => %s,\n" % r for r in sorted(rows, key=lambda r: r[0] == "_"))


data = method("private TileFlameData GetTileFlameData(int tileX, int tileY, int type, int tileFrameY)")
out_data = ""
for labels, body in switch_at(data, data.index("switch (num)")):
    if None in labels:
        out_data += "        _ => None, // the torches and the like: `flames.rs` draws them\n"
        continue
    if labels == [7]:
        out_data += "        %s => %s,\n" % (pattern(labels), data_row(body))
        continue
    rows = [(pattern(l), data_row(b)) for l, b in switch_at(body, 0)]
    out_data += "        %s => match style {\n%s        },\n" % (pattern(labels), arms(rows))

draw = method("private void DrawSingleTile_Flames(")
out_draw = ""
for labels, body in switch_at(draw, draw.rindex("switch (num9)")):
    if labels[0] not in (1, 2, 4):
        continue
    num = labels[0]
    rows = []
    for l, b in switch_at(body, 0):
        if None in l:
            least = re.search(r"bool \w+ = \w+ >= (\d+);", body).group(1)
            new, old = re.split(r"\n\t+else\n", b)
            rows.append(("%s.." % least, loop_row(new, num)))
            rows.append(("_", loop_row(old, num)))
        else:
            rows.append((pattern(l), loop_row(b, num)))
    # The default's `>= least` test comes after the named cases: keep vanilla's order.
    named = [r for r in rows if r[0] != "_" and not r[0].endswith("..")]
    tail = [r for r in rows if r[0].endswith("..")] + [r for r in rows if r[0] == "_"]
    out_draw += "        %d => match style {\n%s        },\n" % (num, "".join("            %s => %s,\n" % r for r in named + tail))

new = """// GENERATED by tools/gen-tile-flames.py from vanilla's TileDrawing.cs. Do not edit: rerun the generator (`--check` compares).

use super::flames::{Flame, FlameColor::*};

/// `TileDrawing.GetTileFlameData`: the flame of `Images/Flame_{num}` for a furniture style. `None` draws nothing.
#[rustfmt::skip]
pub(super) fn data(num: u16, style: i32) -> Option<Flame> {
    match num {
%s    }
}

/// The per-style loops of `TileDrawing.DrawSingleTile_Flames` for the candles (1), candelabras (2) and lamps (4).
#[rustfmt::skip]
pub(super) fn standing(num: u16, style: i32) -> Option<Flame> {
    match num {
%s        _ => None,
    }
}
""" % (out_data, out_draw)

if "--check" in sys.argv:
    ok = os.path.exists(OUT) and open(OUT).read() == new
    print("flame_tables.rs " + ("up to date" if ok else "DIFFERS"))
    sys.exit(0 if ok else 1)
open(OUT, "w").write(new)
print("wrote", os.path.relpath(OUT, ROOT), new.count("Some("), "rows")
