#!/usr/bin/env python3
"""Generate rust/crates/terraria_rs/src/player/minecart_table.rs from pristine Minecart.Initialize (plans/61 unit 47).

The per-frame statements of Initialize (from `int num = 0;` to the decoration texture positions) are interpreted: the
assignments to `_leftSideConnection[num]`, `_rightSideConnection[num]`, `_trackType[num]`, `_boostLeft[num]`,
`_tileHeight[num][k]`, `num++`, and single-statement `for` loops over `_tileHeight[num][var]`. `_texturePosition` is
presentation and skipped. Any other statement stops the script. The derived tables follow the pristine code after the
frames (the height transform, `_trackSwitchOptions`, the first pressure / boost frames), written out here in Python.

    tools/gen-minecart-data.py           write the table
    tools/gen-minecart-data.py --check   exit 1 if the file on disk differs (fixed point)
"""
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "pristine", "Terraria", "Minecart.cs")
OUT = os.path.join(ROOT, "rust", "crates", "terraria_rs", "src", "player", "minecart_table.rs")
FRAMES = 36


def fail(msg):
    sys.exit("gen-minecart-data: " + msg)


def frame_statements():
    text = open(SRC).read()
    body = text[text.index("public static void Initialize()"):]
    start = body.index("int num = 0;")
    end = body.index("_texturePosition[36] =")
    lines = [l.strip() for l in body[start:end].splitlines()]
    return [l for l in lines if l]


def evaluate(expr, env):
    expr = expr.strip()
    if re.fullmatch(r"-?\d+", expr):
        return int(expr)
    m = re.fullmatch(r"(\w+|\d+) ([+-]) (\w+|\d+)", expr)
    if m:
        a = int(m.group(1)) if m.group(1).lstrip("-").isdigit() else env[m.group(1)]
        b = int(m.group(3)) if m.group(3).isdigit() else env[m.group(3)]
        return a + b if m.group(2) == "+" else a - b
    if expr in env:
        return env[expr]
    fail("expression " + expr)


def run():
    left = [0] * FRAMES
    right = [0] * FRAMES
    track_type = [0] * FRAMES
    boost_left = [False] * FRAMES
    height = [[5] * 8 for _ in range(FRAMES)]
    env = {}
    stmts = frame_statements()
    i = 0

    def assign(stmt, local):
        m = re.fullmatch(r"_(leftSideConnection|rightSideConnection|trackType|boostLeft)\[num\] = (.+);", stmt)
        if m:
            name, value = m.group(1), m.group(2)
            target = {"leftSideConnection": left, "rightSideConnection": right, "trackType": track_type, "boostLeft": boost_left}[name]
            target[local["num"]] = {"true": True, "false": False}.get(value, None) if name == "boostLeft" else evaluate(value, local)
            return True
        m = re.fullmatch(r"_tileHeight\[num\]\[(\w+)\] = (.+);", stmt)
        if m:
            height[local["num"]][evaluate(m.group(1), local)] = evaluate(m.group(2), local)
            return True
        if stmt.startswith("_texturePosition[num] ="):
            return True
        return False

    while i < len(stmts):
        s = stmts[i]
        if s == "int num = 0;":
            env["num"] = 0
        elif s == "num++;":
            env["num"] += 1
        elif assign(s, env):
            pass
        else:
            m = re.fullmatch(r"for \(int (\w+) = (\d+); \1 < (\d+); \1\+\+\)", s)
            if not m or stmts[i + 1] != "{" or stmts[i + 3] != "}":
                fail("statement " + s)
            var, lo, hi = m.group(1), int(m.group(2)), int(m.group(3))
            for v in range(lo, hi):
                local = dict(env)
                local[var] = v
                if not assign(stmts[i + 2], local):
                    fail("loop body " + stmts[i + 2])
            i += 3
        i += 1
    if env.get("num") != FRAMES:
        fail("expected %d frames, found %s" % (FRAMES, env.get("num")))

    # for each frame: a height >= 0 becomes (8 - h) * 2.
    for row in height:
        for k in range(8):
            if row[k] >= 0:
                row[k] = (8 - row[k]) * 2
    # _trackSwitchOptions[0..64].
    switch = [None] * 64
    for n23 in range(64):
        n24 = sum(1 for b in range(8) if (n23 >> b) & 1)
        opts = []
        for f in range(FRAMES):
            n28 = {0: 1, 1: 2, 2: 4}.get(left[f], 0) | {0: 8, 1: 0x10, 2: 0x20}.get(right[f], 0)
            if n24 < 2:
                if n23 != n28:
                    continue
            elif n28 == 0 or (n23 & n28) != n28:
                continue
            opts.append(f)
        if opts:
            switch[n23] = opts
    first_pressure = first_left = first_right = -1
    for f in range(FRAMES):
        if track_type[f] == 1 and first_pressure == -1:
            first_pressure = f
        elif track_type[f] == 2:
            if boost_left[f]:
                if first_left == -1:
                    first_left = f
            elif first_right == -1:
                first_right = f
    return left, right, track_type, boost_left, height, switch, (first_pressure, first_left, first_right)


def render(t):
    left, right, track_type, boost_left, height, switch, firsts = t
    ints = lambda xs: "[" + ", ".join(str(x) for x in xs) + "]"
    out = [
        "//! GENERATED by tools/gen-minecart-data.py from pristine Minecart.Initialize (plans/61 unit 47). Do not edit by hand.",
        "//!",
        "//! The track frame tables (`Tile.frameX` is the front track, `frameY` the back track, -1 none). Heights are final:",
        "//! pixels below the tile top, or -1 (end), -2 (bumper), -3 (ramp), -4 (open end).",
        "",
        "/// Track frames (`Minecart.TotalFrames`).",
        "pub const TRACK_FRAMES: usize = %d;" % FRAMES,
        "/// `_leftSideConnection` / `_rightSideConnection`: -1 none, 0 top, 1 middle, 2 bottom.",
        "pub static LEFT_SIDE_CONNECTION: [i32; TRACK_FRAMES] = %s;" % ints(left),
        "pub static RIGHT_SIDE_CONNECTION: [i32; TRACK_FRAMES] = %s;" % ints(right),
        "/// `_trackType`: 0 normal, 1 pressure plate, 2 booster.",
        "pub static TRACK_TYPE: [i32; TRACK_FRAMES] = %s;" % ints(track_type),
        "/// `_boostLeft`.",
        "pub static BOOST_LEFT: [bool; TRACK_FRAMES] = [%s];" % ", ".join("true" if b else "false" for b in boost_left),
        "/// `_tileHeight[frame][x / 2]`.",
        "pub static TILE_HEIGHT: [[i32; 8]; TRACK_FRAMES] = [",
    ]
    out += ["    %s," % ints(row) for row in height]
    out += ["];", "/// `_trackSwitchOptions[neighbour mask]` (None: pristine's null).", "pub static TRACK_SWITCH_OPTIONS: [Option<&[i32]>; 64] = ["]
    out += ["    %s," % ("None" if o is None else "Some(&%s)" % ints(o)) for o in switch]
    out += [
        "];",
        "/// `_firstPressureFrame`, `_firstLeftBoostFrame`, `_firstRightBoostFrame`.",
        "pub const FIRST_PRESSURE_FRAME: i16 = %d;" % firsts[0],
        "pub const FIRST_LEFT_BOOST_FRAME: i16 = %d;" % firsts[1],
        "pub const FIRST_RIGHT_BOOST_FRAME: i16 = %d;" % firsts[2],
        "",
    ]
    return "\n".join(out)


def main():
    text = render(run())
    if "--check" in sys.argv:
        same = os.path.exists(OUT) and open(OUT).read() == text
        print("gen-minecart-data: " + ("same" if same else "differs"))
        sys.exit(0 if same else 1)
    open(OUT, "w").write(text)
    print("gen-minecart-data: wrote " + os.path.relpath(OUT, ROOT))


if __name__ == "__main__":
    main()
